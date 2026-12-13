use std::{
    cmp::min,
    collections::HashMap,
    fs,
    path::Path,
    sync::Arc,
    thread::{self, JoinHandle},
};

use crate::{
    core::spice::{
        dcsweep_multiproc::{
            chain::{chain, ErrorStage},
            SweepCompletionErr, ThreadConfig, ThreadReturn, _DCSweepReport,
        },
        modes::dc_sweep_mode::DCSweepResult,
    },
    sync_cell::SyncCell,
};

fn thread_evoke(
    thconfig: &ThreadConfig,
    start_val: f64,
    count: u64, // number of points for this thread (integer, no float compare)
    step: f64,
    variable_index : usize,
    base_num: u64, // base index used to compute hashmap keys
    th_number: u64,
    res_map: Arc<SyncCell<HashMap<u64, DCSweepResult>>>,
) -> ThreadReturn {
    // working_dir/<uid>_T<no>/
    let wdir = Path::new(&thconfig.working_dir)
        .join(thconfig.thread_identifier.to_string() + "_T" + &th_number.to_string());
    let _ = fs::create_dir(wdir.clone());

    let mut err_map: HashMap<u64, ErrorStage> = HashMap::new();
    let mut done: u64 = 0;

    for i in 0..count {
        // computed from the index, so float error never accumulates
        let val = start_val + step * (i as f64);

        let handle = chain(
            &thconfig.graph_pointer,
            &thconfig.ele, // element we are sweeping
            variable_index,
            val,
            wdir.to_string_lossy(),       // the working dir
            thconfig.ngspice_exe.clone(), // exe
            thconfig.exec_timeout,        // simulation timeout
        );

        match handle {
            Ok(r) => {
                done += 1;
                res_map.borrow_mut().insert(base_num + i, r);
            }
            Err(e) => {
                err_map.insert(base_num + i, e);
            }
        }
    }

    // TODO: clean the directory along with the temp files...

    ThreadReturn {
        errors: err_map,
        errors_num: count - done,
        done,
        total: count,
        used_wdir: wdir.to_string_lossy().to_string(),
    }
}

fn thread_launcher(
    thconfig: &ThreadConfig,
    base_num: u64,
    starting_val: f64,
    count: u64,
    step: f64,
    variable_index : usize,
    th_number: u64,
    res_vector: &Arc<SyncCell<HashMap<u64, DCSweepResult>>>,
) -> JoinHandle<ThreadReturn> {
    let th_cfg = thconfig.clone();
    let res_v = Arc::clone(res_vector);

    thread::spawn(move || {
        thread_evoke(&th_cfg, starting_val, count, step,variable_index, base_num, th_number, res_v)
    })
}

pub fn thread_scheduler(
    thconfig: &ThreadConfig,
    starting_val: f64,
    stop_val: f64,
    k_max: u64,
    step: f64,
    variable_index : usize
) -> _DCSweepReport {
    let result_storage = Arc::new(SyncCell::new(HashMap::<u64, DCSweepResult>::new()));

    let mut report = _DCSweepReport {
        threads_launched: 0,
        failed_threads: 0,
        total_op_analysis: 0,
        failed_op_analysis: 0,
        fail_err: HashMap::new(),
        reports: Arc::clone(&result_storage),
        early_exit_on_err: None,
    };

    // Validate inputs (these caused the infinite loops)
    if !(starting_val.is_finite() && stop_val.is_finite() && step.is_finite())
        || step == 0.0
        || k_max == 0
    {
        report.early_exit_on_err = Some(SweepCompletionErr::InvalidSweepParams);
        return report;
    }

    // Total number of points computed ONCE.
    // The epsilon stops e.g. 10.0000000001 from becoming 11 points.
    // Works for both directions: span and step have the same sign when the
    // sweep is valid (10 -> 0 with step -1), so the ratio is positive.
    // Opposite signs (e.g. 0 -> 10 with step -1) give 0 points.
    let ratio = (stop_val - starting_val) / step;
    let total_points: u64 = if ratio <= 0.0 {
        0
    } else {
        (ratio - 1e-9).ceil().max(0.0) as u64
    };

    let mut threads: Vec<JoinHandle<ThreadReturn>> = Vec::new();
    let mut launched: u64 = 0;

    while launched < total_points {
        let num_launch = min(k_max, total_points - launched); // always >= 1
        let chunk_start = starting_val + step * (launched as f64);

        threads.push(thread_launcher(
            thconfig,
            launched,
            chunk_start,
            num_launch,
            step,
            variable_index,
            report.threads_launched,
            &result_storage,
        ));

        report.threads_launched += 1;
        launched += num_launch;
    }

    for handle in threads {
        match handle.join() {
            Err(_) => {
                report.failed_threads += 1;
                if thconfig.terminate_on_th_fail {
                    report.early_exit_on_err = Some(SweepCompletionErr::ThreadOpFailed);
                    return report;
                }
            }
            Ok(ret) => {
                report.total_op_analysis += ret.total;
                report.failed_op_analysis += ret.errors_num;
                report.fail_err.extend(ret.errors);

                if ret.errors_num > 0 && thconfig.terminate_on_run_fail {
                    report.early_exit_on_err = Some(SweepCompletionErr::RunOpFailed);
                    return report;
                }
            }
        }
    }

    report
}