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

// Where the parser currently is in the ASCII preamble before the binary payload.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Header,
    Variables,
}

pub fn fetch_real(file_path: &str) -> Result<HashMap<String, Variable>, String> {
    let bytes = fs::read(file_path)
        .map_err(|e| format!("Failed to read '{}': {}", file_path, e))?;
    parse_raw_real(&bytes)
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

pub fn parse_raw_real(bytes: &[u8]) -> Result<HashMap<String, Variable>, String> {
    let mut state = State::Header;

    let mut header: HashMap<String, String> = HashMap::new();
    let mut vars: Vec<Variable> = Vec::new();

    let mut n_vars: usize = 0;
    let mut n_points: usize = 0;
    let mut pos: usize = 0;
    let mut found_binary = false;

    // Scan the ASCII header and variable list byte-by-byte until "Binary:\n",
    // so raw binary floats afterwards are never corrupted by UTF-8 lossy conversion.
    while pos < bytes.len() {
        let line_end = bytes[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map(|i| pos + i)
            .unwrap_or(bytes.len());

        let raw_line = &bytes[pos..line_end];
        pos = if line_end < bytes.len() {
            line_end + 1
        } else {
            bytes.len()
        };

        let line_bytes = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        let line = std::str::from_utf8(line_bytes)
            .map_err(|e| format!("invalid UTF-8 in raw header/variables: {}", e))?;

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
                } else if let Some((key, value)) = line.split_once(':') {
                    header.insert(key.trim().to_string(), value.trim().to_string());
                }
            }

            // ---------- variables: "<index> <name> <type>" ----------
            State::Variables => {
                let trimmed = line.trim();

                if trimmed.is_empty() {
                    continue;
                }

                if trimmed == "Binary:" {
                    // leaving the variables: the count must match the header
                    if vars.len() != n_vars {
                        return Err(format!(
                            "header declares {} variables but {} were listed",
                            n_vars,
                            vars.len()
                        ));
                    }
                    found_binary = true;
                    break;
                }

                if trimmed == "Values:" {
                    return Err(
                        "this is an ASCII raw file. Remove 'set filetype=ascii' to output a binary raw file"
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
        }
    }

    // ---------- binary payload: n_points x n_vars little-endian IEEE-754 f64 ----------
    if !found_binary {
        return Err("raw file ended before the 'Binary:' section".to_string());
    }

    let binary_bytes = &bytes[pos..];
    let expected_values = n_vars
        .checked_mul(n_points)
        .ok_or_else(|| "variable/point count overflow".to_string())?;
    let expected_bytes = expected_values
        .checked_mul(std::mem::size_of::<f64>())
        .ok_or_else(|| "expected byte size overflow".to_string())?;

    if binary_bytes.len() != expected_bytes {
        return Err(format!(
            "expected {} bytes ({} variables x {} points x 8 bytes) but found {} bytes",
            expected_bytes,
            n_vars,
            n_points,
            binary_bytes.len()
        ));
    }

    for var in &mut vars {
        var.values.reserve(n_points);
    }

    for (idx, chunk) in binary_bytes.chunks_exact(8).enumerate() {
        let arr: [u8; 8] = chunk.try_into().expect("chunk size is 8");
        let value = f64::from_le_bytes(arr);
        vars[idx % n_vars].values.push(value);
    }

    Ok(vars.into_iter().map(|v| (v.name.clone(), v)).collect())
}