//! OxyBrush in the browser, for Playground (patches/zbrush.yaml in the openplayground repository).
//!
//! tobj opens an OBJ by its path on the real file system, which a page doesn't have: `tobj` here is tobj with `load_obj` reading
//! the in-memory file system (oxy_mesh::playground) instead. lib.rs takes it through `use web::tobj;`. Native builds don't compile this.

pub mod tobj {
    pub use ::tobj::*;
    use oxy_mesh::playground::std::fs;
    use std::io::Cursor;
    use std::path::Path;

    /// `tobj::load_obj` for a file in memory; materials are not read (the importers drop them).
    pub fn load_obj<P: AsRef<Path>>(path: P, opts: &LoadOptions) -> LoadResult {
        let bytes = fs::read(path).map_err(|_| LoadError::OpenFileFailed)?;
        load_obj_buf(&mut Cursor::new(bytes), opts, |_| Err(LoadError::OpenFileFailed))
    }
}
