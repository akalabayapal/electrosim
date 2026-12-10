use core::{fmt, num};
use std::{
    cmp::min,
    collections::HashMap,
    fmt::{Error, Formatter},
    fs,
    path::Path,
    sync::Arc,
    thread::{self, JoinHandle},
    time::Duration,
};

use parking_lot::RwLock;
use uuid::Uuid;

use crate::{
    core::spice::{
        dcsweep_multiproc::{_DCSweepReport, SweepCompletionErr, ThreadConfig, ThreadReturn, chain::{ErrorStage, chain}}, modes::{dc_sweep_mode::DCSweepResult, helpers::SimError},
    }, graph::elements::{Element, Graph}, sync_cell::SyncCell,
};




fn thread_evoke(
    thconfig: &ThreadConfig,
    start_val: f64,
    stop_val: f64,
    step: f64,
    base_num: u64, // base num to calc hashmap key
    th_number: u64,
    res_map: Arc<SyncCell<HashMap<u64, DCSweepResult>>>,
) -> ThreadReturn {
    /*

    @Args : 1. total_th = Total number of threads
            2. k = The number of item to process per thread
            3. th_number = the number of this thread
     */

    // make a sub dir inside the temp folder to track this thread content
    // working_dir/uid_T<no>/
    let wdir = Path::new(&thconfig.working_dir)
        .join(thconfig.thread_identifier.to_string() + "_T" + &th_number.to_string());
    fs::create_dir(wdir.clone());

    let mut start = start_val; // this gives the starting value of the processing element
    let stop = stop_val;

    let mut err_map = HashMap::new();

    let mut done: u64 = 0;
    let mut total = 0;

    while start < stop {
        let handle = chain(
            &thconfig.graph_pointer,
            &thconfig.ele, // element we are sweeping
            start,
            wdir.to_string_lossy(),       // the working dir
            thconfig.ngspice_exe.clone(), // exe
            thconfig.exec_timeout,
        ); // simulation timeout

        if handle.is_err() {
            err_map.insert(base_num + total, handle.err().unwrap());
        } else {
            done += 1;
            res_map
                .borrow_mut()
                .insert(base_num + total, handle.unwrap());

            // println!("Report insterted at : {}",base_num + total);
        }

        start += step;
        total += 1;
    }

    return ThreadReturn {
        errors: err_map,
        errors_num: total - done,
        done: done,
        total: total,
        used_wdir: wdir.to_string_lossy().to_string(),
    };
}

fn thread_launcher(
    thconfig: &ThreadConfig,
    base_num: u64,
    starting_val: f64,
    stop_val: f64,
    step: f64,
    th_number: u64,
    res_vector: &Arc<SyncCell<HashMap<u64, DCSweepResult>>>,
) -> JoinHandle<ThreadReturn> {
    // Launches a thread for the dedicated work and returns a handle for the thread.
    // this needs tobe handled later
    let th_cfg = thconfig.clone();
    let res_v = Arc::clone(res_vector);

    // return handle
    thread::spawn(move || {
        thread_evoke(
            &th_cfg,
            starting_val,
            stop_val,
            step,
            base_num,
            base_num,
            res_v,
        )
    })
}

pub fn thread_scheduler(
    thconfig: &ThreadConfig,
    starting_val: f64,
    stop_val: f64,
    k_max: u64,
    step: f64,
) -> _DCSweepReport {
    // Accumualators
    let mut threads: Vec<JoinHandle<ThreadReturn>> = Vec::new();
    let mut failed_threads: u64 = 0;

    let mut fails: u64 = 0;
    let mut total_ran: u64 = 0;

    let mut fail_reasons: HashMap<u64, ErrorStage> = HashMap::new();

    let mut no_th = 0;
    let mut start_point = starting_val;
    let mut total_l = 0;

    let result_storage = Arc::new(SyncCell::new(HashMap::<u64, DCSweepResult>::new()));

    while (start_point < stop_val) {
        let num_launch = min(k_max, ((stop_val - start_point) / step) as u64);

        // println!("Launched {} on a thread...base : {}",num_launch,total_l);

        // num_launch is no of items to be processed
        threads.push(thread_launcher(
            thconfig,
            total_l,
            start_point,
            start_point + num_launch as f64 * step,
            step,
            no_th,
            &result_storage,
        ));

        no_th += 1; // change th no

        start_point = start_point + step * (num_launch as f64);
        total_l += num_launch;
    }

    for handle in threads {
        let res = handle.join();

        // check for failure
        if (res.is_err()) {
            failed_threads += 1;

            if (thconfig.terminate_on_run_fail) {
                return _DCSweepReport {
                    threads_launched: no_th,
                    failed_threads: failed_threads,
                    total_op_analysis: total_ran,
                    failed_op_analysis: fails,

                    fail_err: fail_reasons,
                    reports: result_storage,
                    early_exit_on_err : Some(SweepCompletionErr::ThreadOpFailed)
                };
            }
            continue;
        }

        // the return
        let thread_ret = res.unwrap();

        // println!("{}",thread_ret);

        // accumulate fails and total runs
        fails += thread_ret.errors_num;

        if(fails > 0) {

            return _DCSweepReport {
                    threads_launched: no_th,
                    failed_threads: failed_threads,
                    total_op_analysis: total_ran,
                    failed_op_analysis: fails,

                    fail_err: fail_reasons,
                    reports: result_storage,
                    early_exit_on_err : Some(SweepCompletionErr::RunOpFailed)
                };

        }

        total_ran += thread_ret.total;
        // add fails also
        fail_reasons.extend(thread_ret.errors);

        // now make
    }

    _DCSweepReport {
        threads_launched: no_th,
        failed_threads: failed_threads,
        total_op_analysis: total_ran,
        failed_op_analysis: fails,

        fail_err: fail_reasons,
        reports: result_storage,
        early_exit_on_err : None
    }
}
