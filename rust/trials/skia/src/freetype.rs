//! The version of the FreeType this process runs on. It is the system's: the prebuilt Skia links to it when the
//! program starts, and it hints and rasterises every glyph, so the sidecar names it beside the toolkit's version.
//! The toolkit has no call for this, hence these three functions of FreeType's own C interface.

use std::ffi::{c_int, c_void};
use std::ptr;

unsafe extern "C" {
    fn FT_Init_FreeType(library: *mut *mut c_void) -> c_int;
    fn FT_Library_Version(library: *mut c_void, major: *mut c_int, minor: *mut c_int, patch: *mut c_int);
    fn FT_Done_FreeType(library: *mut c_void) -> c_int;
}

pub fn version() -> Option<String> {
    let (mut library, mut major, mut minor, mut patch) = (ptr::null_mut(), 0, 0, 0);
    // A library object of this function's own, opened to be asked its version and closed again. Skia's is not touched.
    unsafe {
        if FT_Init_FreeType(&mut library) != 0 {
            return None;
        }
        FT_Library_Version(library, &mut major, &mut minor, &mut patch);
        FT_Done_FreeType(library);
    }
    Some(format!("{major}.{minor}.{patch}"))
}
