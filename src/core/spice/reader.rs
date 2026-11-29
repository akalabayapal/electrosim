use std::collections::HashMap;
use std::fs;

#[derive(Debug, Clone, PartialEq)]
pub enum VariableType {
    Voltage,
    Current,
    Other,
}

#[derive(Debug, Clone)]
pub struct Variable {
    pub name: String,
    pub data_type: VariableType,
    pub values: Vec<f64>, // one value per point (op: exactly one)
}

// Where the parser currently is in the file.
// An enum makes "both flags true" / "neither flag true" impossible.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Header,
    Variables,
    Values,
}

pub fn fetch_real(file_path: &str) -> Result<HashMap<String, Variable>, String> {
    let bytes = fs::read(file_path)
        .map_err(|e| format!("Failed to read '{}': {}", file_path, e))?;
    let text = String::from_utf8_lossy(&bytes);
    parse_raw_real(&text)
}

/// "v(n0)" -> Some("N0"), anything else -> None
fn node_name_from_vector(raw: &str) -> Option<String> {
    raw.strip_prefix("v(")?
        .strip_suffix(')')
        .map(|n| n.to_uppercase())
}

/// "i(v0)" -> Some("V0"), "i(@r0[i])" -> Some("@R0[I]"), anything else -> None
fn current_name_from_vector(raw: &str) -> Option<String> {
    raw.strip_prefix("i(")?
        .strip_suffix(')')
        .map(|n| n.to_uppercase())
}

fn header_number(header: &HashMap<String, String>, key: &str) -> Result<usize, String> {
    header
        .get(key)
        .ok_or_else(|| format!("raw header is missing '{}'", key))?
        .parse::<usize>()
        .map_err(|_| format!("raw header field '{}' is not a number", key))
}

pub fn parse_raw_real(text: &str) -> Result<HashMap<String, Variable>, String> {
    let mut state = State::Header;

    let mut header: HashMap<String, String> = HashMap::new();
    let mut vars: Vec<Variable> = Vec::new();

    let mut n_vars: usize = 0;
    let mut n_points: usize = 0;
    let mut count: usize = 0; // how many values have been read so far


    for line in text.lines() {
        match state {
            // ---------- header: "Key: value" lines ----------
            State::Header => {
                if line.trim() == "Variables:" {
                    // leaving the header: everything in it is known, so validate it now
                    let flags = header.get("Flags").map(|s| s.as_str()).unwrap_or("");
                    if flags != "real" {
                        return Err(format!(
                            "unsupported raw file (Flags: '{}'). Only real data (op / dc / tran) is supported",
                            flags
                        ));
                    }

                    n_vars = header_number(&header, "No. Variables")?;
                    n_points = header_number(&header, "No. Points")?;
                    if n_vars == 0 {
                        return Err("raw file declares 0 variables".to_string());
                    }

                    vars.reserve(n_vars);
                    state = State::Variables;
                }
                
                 else if let Some((key, value)) = line.split_once(':') {

                  
                    header.insert(key.trim().to_string(), value.trim().to_string());
                }
            }

            // ---------- variables: "<index> <name> <type>" ----------
            State::Variables => {
                let trimmed = line.trim();

                if trimmed.is_empty() {
                    continue;
                }

                if trimmed == "Values:" {
                    // leaving the variables: the count must match the header
                    if vars.len() != n_vars {
                        return Err(format!(
                            "header declares {} variables but {} were listed",
                            n_vars,
                            vars.len()
                        ));
                    }
                    state = State::Values;
                    continue;
                }

                if trimmed == "Binary:" {
                    return Err(
                        "this is a binary raw file. Add 'set filetype=ascii' before 'write' in the control block"
                            .to_string(),
                    );
                }

                let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                if tokens.len() < 3 {
                    return Err(format!("bad variable line: '{}'", line));
                }

                let raw_name = tokens[1].to_lowercase();
                let data_type = match tokens[2] {
                    "voltage" => VariableType::Voltage,
                    "current" => VariableType::Current,
                    _ => VariableType::Other,
                };

                // "v(n0)" -> "N0", "i(@r0[i])" -> "@R0[I]".
                // Unrecognised shapes keep their raw ngspice name.
                let name = match data_type {
                    VariableType::Voltage => node_name_from_vector(&raw_name),
                    VariableType::Current => current_name_from_vector(&raw_name),
                    VariableType::Other => None,
                }
                .unwrap_or_else(|| raw_name.to_uppercase());

                vars.push(Variable {
                    name,
                    data_type,
                    values: Vec::new(),
                });
            }

            // ---------- values: one number per line, variable order repeats per point ----------
            State::Values => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                // first line of a point is "<point index> <value>", the others are "<value>",
                // so the last token is always the value
                let Some(token) = trimmed.split_whitespace().last() else {
                    continue;
                };

                let value: f64 = token.parse().map_err(|_| {
                    format!("could not parse '{}' as a number (line: '{}')", token, line)
                })?;

                // flattened table: variable = count % n_vars, point = count / n_vars
                vars[count % n_vars].values.push(value);
                count += 1;
            }
        }
    }

    // ---------- end of file checks ----------
    if state != State::Values {
        return Err("raw file ended before the 'Values:' section".to_string());
    }

    if count != n_vars * n_points {
        return Err(format!(
            "expected {} values ({} variables x {} points) but found {}",
            n_vars * n_points,
            n_vars,
            n_points,
            count
        ));
    }



    Ok(vars.into_iter().map(|v| (v.name.clone(), v)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERIES_RAW: &str = "Title: 2 resistance in series
Date: Tue Nov 24 11:39:23 2026
Command: ngspice-47
Plotname: Operating Point
Flags: real
No. Variables: 4
No. Points: 1
Variables:
\t0\tv(n0)\tvoltage
\t1\tv(n1)\tvoltage
\t2\ti(@r0[i])\tcurrent
\t3\ti(v0)\tcurrent
Values:
 0\t1.000000000000000e+03
\t6.666666666666666e+02
\t3.333333333333333e+00
\t-3.333333333333333e+00
";

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn voltages_land_in_the_right_variable() {
        let d = parse_raw_real(SERIES_RAW).unwrap();
        assert!(close(d["N0"].values[0], 1000.0));
        assert!(close(d["N1"].values[0], 666.6666666666666));
        assert_eq!(d["N0"].data_type, VariableType::Voltage);
    }

    #[test]
    fn currents_are_keyed_without_the_wrapper() {
        let d = parse_raw_real(SERIES_RAW).unwrap();
        assert!(close(d["V0"].values[0], -3.333333333333333)); // from i(v0)
        assert!(close(d["@R0[I]"].values[0], 3.333333333333333)); // from i(@r0[i])
        assert_eq!(d["V0"].data_type, VariableType::Current);
    }

    #[test]
    fn two_points_are_split_by_variable() {
        // a dc-style file: 2 variables, 2 points
        let raw = "Flags: real
No. Variables: 2
No. Points: 2
Variables:
\t0\tv-sweep\tvoltage
\t1\tv(n1)\tvoltage
Values:
 0\t0.0
\t0.0
 1\t5.0
\t3.0
";
        let d = parse_raw_real(raw).unwrap();
        assert_eq!(d["V-SWEEP"].values, vec![0.0, 5.0]);
        assert_eq!(d["N1"].values, vec![0.0, 3.0]);
    }

    #[test]
    fn complex_file_is_rejected() {
        let raw = SERIES_RAW.replace("Flags: real", "Flags: complex");
        assert!(parse_raw_real(&raw).is_err());
    }

    #[test]
    fn binary_file_is_rejected_with_a_hint() {
        let raw = SERIES_RAW.replace("Values:", "Binary:");
        let err = parse_raw_real(&raw).unwrap_err();
        assert!(err.contains("ascii"));
    }

    #[test]
    fn missing_value_is_rejected() {
        let raw = SERIES_RAW.replace("\t-3.333333333333333e+00\n", "");
        assert!(parse_raw_real(&raw).is_err());
    }

    #[test]
    fn garbage_value_is_rejected() {
        let raw = SERIES_RAW.replace("6.666666666666666e+02", "abc");
        assert!(parse_raw_real(&raw).is_err());
    }

    #[test]
    fn missing_values_section_is_rejected() {
        let cut = SERIES_RAW.split("Values:").next().unwrap();
        assert!(parse_raw_real(cut).is_err());
    }

    #[test]
    fn variable_count_mismatch_is_rejected() {
        let raw = SERIES_RAW.replace("No. Variables: 4", "No. Variables: 5");
        assert!(parse_raw_real(&raw).is_err());
    }
}