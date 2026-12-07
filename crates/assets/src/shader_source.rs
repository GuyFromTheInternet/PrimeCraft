//! WGSL sources under `shaders/`, put together the way the Java PrimeCraft put its GLSL together.
//!
//! WGSL has no preprocessor, so lines starting with `#` are ours:
//!
//! - `#include "name.wgsl"` pulls in `shaders/include/name.wgsl`, once per program;
//! - `#ifdef NAME`, `#ifndef NAME`, `#else`, `#endif` keep or drop lines, by flags given when loading or set with
//! - `#define NAME`.
//!
//! One file can so make several programs (terrain or not, shadows on or off). Values that vary go through WGSL
//! `override` constants instead, set when the pipeline is made. The result keeps a map from each of its lines back to
//! the file and line it came from, so a compile error names the real place ([`ShaderSource::locate`]).

use crate::{AssetError, Assets};
use std::collections::HashSet;

/// A preprocessed program.
#[derive(Clone, Debug)]
pub struct ShaderSource {
    /// The WGSL, ready for the compiler.
    pub text: String,
    /// Every file that went in, the main one first.
    pub files: Vec<String>,
    /// For each line of `text`: which of `files` it came from, and its line number there.
    lines: Vec<(u16, u32)>,
}

impl ShaderSource {
    /// Loads `shaders/<file>` with its includes, keeping the lines that `flags` select.
    pub fn load(assets: &Assets, file: &str, flags: &[&str]) -> Result<Self, AssetError> {
        let mut source = ShaderSource { text: String::new(), files: Vec::new(), lines: Vec::new() };
        let mut defined: HashSet<String> = flags.iter().map(|f| (*f).to_owned()).collect();
        let mut included = HashSet::new();
        source.append(assets, &format!("shaders/{file}"), &mut defined, &mut included)?;
        Ok(source)
    }

    /// Builds a program from text in memory rather than files (for tests and generated code).
    pub fn from_text(name: &str, text: &str) -> Self {
        let lines = (1..=text.lines().count() as u32).map(|n| (0, n)).collect();
        ShaderSource { text: text.to_owned(), files: vec![name.to_owned()], lines }
    }

    /// Where line `line` (1-based) of [`ShaderSource::text`] came from: the file and its line there.
    pub fn locate(&self, line: u32) -> Option<(&str, u32)> {
        let &(file, at) = self.lines.get(line.checked_sub(1)? as usize)?;
        Some((self.files[file as usize].as_str(), at))
    }

    fn append(
        &mut self,
        assets: &Assets,
        path: &str,
        defined: &mut HashSet<String>,
        included: &mut HashSet<String>,
    ) -> Result<(), AssetError> {
        if self.files.len() > 32 {
            return Err(AssetError::Shader {
                file: path.to_owned(),
                reason: format!("too many includes, or includes in a loop: {:?}", self.files),
            });
        }
        let number = self.files.len() as u16;
        self.files.push(path.to_owned());
        let text = assets.read_text(path)?;
        let fail = |line: usize, reason: &str| AssetError::Shader {
            file: format!("{path}:{}", line + 1),
            reason: reason.to_owned(),
        };
        // One entry per open #if: whether its lines are kept, and whether an #else was seen.
        let mut stack: Vec<(bool, bool)> = Vec::new();
        let active = |stack: &[(bool, bool)]| stack.iter().all(|&(keep, _)| keep);
        for (i, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            let Some(directive) = trimmed.strip_prefix('#') else {
                if active(&stack) {
                    self.text.push_str(line);
                    self.text.push('\n');
                    self.lines.push((number, i as u32 + 1));
                }
                continue;
            };
            let (word, rest) = directive.split_once(char::is_whitespace).unwrap_or((directive, ""));
            let rest = rest.trim();
            match word {
                "ifdef" | "ifndef" => {
                    if rest.is_empty() {
                        return Err(fail(i, "#ifdef and #ifndef need a name"));
                    }
                    let keep = defined.contains(rest) == (word == "ifdef");
                    stack.push((keep, false));
                }
                "else" => match stack.last_mut() {
                    Some((keep, seen_else @ false)) => {
                        *keep = !*keep;
                        *seen_else = true;
                    }
                    _ => return Err(fail(i, "#else without #ifdef, or a second #else")),
                },
                "endif" => {
                    stack.pop().ok_or_else(|| fail(i, "#endif without #ifdef"))?;
                }
                "define" if active(&stack) => {
                    if rest.is_empty() || rest.contains(char::is_whitespace) {
                        return Err(fail(i, "#define takes one flag name; values go through `override` constants"));
                    }
                    defined.insert(rest.to_owned());
                }
                "include" if active(&stack) => {
                    let name = rest
                        .strip_prefix('"')
                        .and_then(|r| r.strip_suffix('"'))
                        .ok_or_else(|| fail(i, "write #include \"name.wgsl\""))?;
                    if included.insert(name.to_owned()) {
                        self.append(assets, &format!("shaders/include/{name}"), defined, included)?;
                    }
                }
                "define" | "include" => {}
                _ => return Err(fail(i, &format!("unknown directive #{word}"))),
            }
        }
        if !stack.is_empty() {
            return Err(AssetError::Shader { file: path.to_owned(), reason: "#ifdef without #endif".into() });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_assets(files: &[(&str, &str)]) -> (Assets, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("pc-assets-test-{}-{}", std::process::id(), files.len()));
        let _ = std::fs::remove_dir_all(&dir);
        for (name, text) in files {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        (Assets::at(&dir), dir)
    }

    #[test]
    fn includes_flags_and_line_map() {
        let (assets, dir) = temp_assets(&[
            ("shaders/main.wgsl", "#include \"common.wgsl\"\n#ifdef TERRAIN\nterrain\n#else\nplain\n#endif\nlast\n"),
            ("shaders/include/common.wgsl", "common1\n#include \"common.wgsl\"\ncommon2\n"),
        ]);
        let plain = ShaderSource::load(&assets, "main.wgsl", &[]).unwrap();
        assert_eq!(plain.text, "common1\ncommon2\nplain\nlast\n");
        assert_eq!(plain.locate(2), Some(("shaders/include/common.wgsl", 3)));
        assert_eq!(plain.locate(4), Some(("shaders/main.wgsl", 7)));
        let terrain = ShaderSource::load(&assets, "main.wgsl", &["TERRAIN"]).unwrap();
        assert!(terrain.text.contains("terrain\n") && !terrain.text.contains("plain"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unbalanced_is_an_error() {
        let (assets, dir) = temp_assets(&[("shaders/bad.wgsl", "#ifdef X\nfoo\n")]);
        assert!(ShaderSource::load(&assets, "bad.wgsl", &[]).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
