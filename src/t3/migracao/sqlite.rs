//! Acesso somente leitura ao SQLite do T3 Code, carregando `sqlite3` dinamicamente (sem dependência nativa no build).

use libloading::Library;
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    ptr,
};

pub(super) type Row = HashMap<String, Option<String>>;

pub(super) type DbHandle = *mut c_void;
pub(super) type StatementHandle = *mut c_void;
pub(super) type OpenV2 = unsafe extern "C" fn(*const c_char, *mut DbHandle, c_int, *const c_char) -> c_int;
pub(super) type Close = unsafe extern "C" fn(DbHandle) -> c_int;
pub(super) type ErrorMessage = unsafe extern "C" fn(DbHandle) -> *const c_char;
pub(super) type Exec = unsafe extern "C" fn(
    DbHandle,
    *const c_char,
    *mut c_void,
    *mut c_void,
    *mut *mut c_char,
) -> c_int;
pub(super) type PrepareV2 = unsafe extern "C" fn(
    DbHandle,
    *const c_char,
    c_int,
    *mut StatementHandle,
    *mut *const c_char,
) -> c_int;
pub(super) type Step = unsafe extern "C" fn(StatementHandle) -> c_int;
pub(super) type Finalize = unsafe extern "C" fn(StatementHandle) -> c_int;
pub(super) type ColumnCount = unsafe extern "C" fn(StatementHandle) -> c_int;
pub(super) type ColumnName = unsafe extern "C" fn(StatementHandle, c_int) -> *const c_char;
pub(super) type ColumnType = unsafe extern "C" fn(StatementHandle, c_int) -> c_int;
pub(super) type ColumnText = unsafe extern "C" fn(StatementHandle, c_int) -> *const u8;
pub(super) type ColumnBytes = unsafe extern "C" fn(StatementHandle, c_int) -> c_int;

pub(super) struct SqliteApi {
    open_v2: OpenV2,
    close: Close,
    error_message: ErrorMessage,
    exec: Exec,
    prepare_v2: PrepareV2,
    step: Step,
    finalize: Finalize,
    column_count: ColumnCount,
    column_name: ColumnName,
    column_type: ColumnType,
    column_text: ColumnText,
    column_bytes: ColumnBytes,
}

pub(super) struct Sqlite {
    handle: DbHandle,
    api: SqliteApi,
    _library: Library,
}

impl Sqlite {
    pub(super) fn open(path: &Path, readonly: bool) -> crate::local::Result<Self> {
        #[cfg(target_os = "windows")]
        let library_name = "winsqlite3.dll";
        #[cfg(target_os = "macos")]
        let library_name = "libsqlite3.dylib";
        #[cfg(all(unix, not(target_os = "macos")))]
        let library_name = "libsqlite3.so.0";
        #[cfg(not(any(windows, unix)))]
        let library_name = "sqlite3.dll";

        // No Windows, esta é a biblioteca SQLite do sistema. O importador mantém a biblioteca
        // carregada até fechar a conexão, sem precisar compilar ou distribuir uma cópia nativa.
        let library = unsafe { Library::new(library_name)? };
        unsafe fn symbol<T: Copy>(library: &Library, name: &[u8]) -> crate::local::Result<T> {
            Ok(*unsafe { library.get::<T>(name) }?)
        }
        let api = unsafe {
            SqliteApi {
                open_v2: symbol(&library, b"sqlite3_open_v2\0")?,
                close: symbol(&library, b"sqlite3_close\0")?,
                error_message: symbol(&library, b"sqlite3_errmsg\0")?,
                exec: symbol(&library, b"sqlite3_exec\0")?,
                prepare_v2: symbol(&library, b"sqlite3_prepare_v2\0")?,
                step: symbol(&library, b"sqlite3_step\0")?,
                finalize: symbol(&library, b"sqlite3_finalize\0")?,
                column_count: symbol(&library, b"sqlite3_column_count\0")?,
                column_name: symbol(&library, b"sqlite3_column_name\0")?,
                column_type: symbol(&library, b"sqlite3_column_type\0")?,
                column_text: symbol(&library, b"sqlite3_column_text\0")?,
                column_bytes: symbol(&library, b"sqlite3_column_bytes\0")?,
            }
        };
        let path = CString::new(path.to_string_lossy().as_bytes())?;
        let mut handle = ptr::null_mut();
        let flags = if readonly {
            0x0000_0001
        } else {
            0x0000_0002 | 0x0000_0004
        };
        let result = unsafe { (api.open_v2)(path.as_ptr(), &mut handle, flags, ptr::null()) };
        if result != 0 {
            let message = if handle.is_null() {
                "não foi possível abrir o SQLite".to_owned()
            } else {
                unsafe {
                    CStr::from_ptr((api.error_message)(handle))
                        .to_string_lossy()
                        .into_owned()
                }
            };
            if !handle.is_null() {
                unsafe {
                    (api.close)(handle);
                }
            }
            return Err(std::io::Error::other(message).into());
        }
        Ok(Self {
            handle,
            api,
            _library: library,
        })
    }

    pub(super) fn error(&self) -> std::io::Error {
        let message = unsafe {
            CStr::from_ptr((self.api.error_message)(self.handle))
                .to_string_lossy()
                .into_owned()
        };
        std::io::Error::other(message)
    }

    pub(super) fn exec_batch(&self, sql: &str) -> crate::local::Result<()> {
        let sql = CString::new(sql)?;
        let code = unsafe {
            (self.api.exec)(
                self.handle,
                sql.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if code == 0 {
            Ok(())
        } else {
            Err(self.error().into())
        }
    }

    pub(super) fn query(&self, sql: &str) -> crate::local::Result<Vec<Row>> {
        let sql = CString::new(sql)?;
        let mut statement = ptr::null_mut();
        let code = unsafe {
            (self.api.prepare_v2)(
                self.handle,
                sql.as_ptr(),
                -1,
                &mut statement,
                ptr::null_mut(),
            )
        };
        if code != 0 {
            return Err(self.error().into());
        }
        let result = (|| {
            let mut rows = Vec::new();
            loop {
                match unsafe { (self.api.step)(statement) } {
                    100 => {
                        let count = unsafe { (self.api.column_count)(statement) };
                        let mut row = Row::new();
                        for index in 0..count {
                            let name = unsafe {
                                CStr::from_ptr((self.api.column_name)(statement, index))
                                    .to_string_lossy()
                                    .into_owned()
                            };
                            let value = if unsafe { (self.api.column_type)(statement, index) } == 5
                            {
                                None
                            } else {
                                let pointer = unsafe { (self.api.column_text)(statement, index) };
                                let length = unsafe { (self.api.column_bytes)(statement, index) }
                                    .max(0) as usize;
                                let bytes = if pointer.is_null() {
                                    &[][..]
                                } else {
                                    unsafe { std::slice::from_raw_parts(pointer, length) }
                                };
                                Some(String::from_utf8_lossy(bytes).into_owned())
                            };
                            row.insert(name, value);
                        }
                        rows.push(row);
                    }
                    101 => break,
                    _ => return Err(self.error().into()),
                }
            }
            Ok(rows)
        })();
        unsafe {
            (self.api.finalize)(statement);
        }
        result
    }
}

impl Drop for Sqlite {
    fn drop(&mut self) {
        unsafe {
            (self.api.close)(self.handle);
        }
    }
}
