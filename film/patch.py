# Only for the film's own copy, applied on the build machine: the cloud Windows has no graphics card, where the program
# turns its glass off. This keeps the glass on and lets the bar's own animation clock run slower, so that every step of
# a movement is drawn; the film plays it back at the real speed. The program's source on this branch stays as released.
import pathlib
p = pathlib.Path("crates/lucent-app/src/main.rs"); s = p.read_text(encoding="utf-8")
def sub(a, b, n=1):
    global s
    assert s.count(a) == n, (a, s.count(a)); s = s.replace(a, b)
sub("let body = if gpu.is_software && body == Body::Live {", "let body = if false && gpu.is_software && body == Body::Live {")
sub("            if self.body == Body::Live {\n                self.body = Body::Solid;\n            }\n            lucent_core::win32::os::set_eco_setting(true);", "")
sub("let body = if body == Body::Live && !gpu_changed && self.software() { Body::Solid } else { body };", "")
sub("let dt = self.last_frame.map_or(1.0 / 60.0, |t| (now - t).as_secs_f32()).min(0.1);", "let dt = self.last_frame.map_or(1.0 / 60.0, |t| (now - t).as_secs_f32()).min(0.1) * std::env::var(\"FILM_SPEED\").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);")
p.write_text(s, encoding="utf-8", newline="\n"); print("OUT patched")
