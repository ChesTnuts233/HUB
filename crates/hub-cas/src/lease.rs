//! GC 与跨调用安装/传输窗口的进程级共享保护。
use crate::{CasError, CasStore, ProcessLock};
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, Weak},
};

struct Lease(File);
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = fs4::FileExt::unlock(&self.0);
    }
}

/// 保持对象在使用期间不被 GC 删除。发布持久根后再释放；不能持有它调用 GC。
/// 同进程同仓库的嵌套保护复用 OS 句柄，避免等待 GC 时递归加锁。
pub struct CasLease {
    _lease: Arc<Lease>,
}

type Leases = Mutex<HashMap<PathBuf, Weak<Lease>>>;
static LEASES: OnceLock<Leases> = OnceLock::new();

impl CasStore {
    /// 覆盖获取对象到持久根发布的完整窗口，GC 在所有进程释放保护后才扫描根。
    /// 锁顺序：外层 install.lock → 此共享保护 → .cas.lock。GC 不得反向获取 install.lock。
    /// # Errors
    /// 文件锁或本进程保护表不可用时返回错误。
    pub fn protect(&self) -> Result<CasLease, CasError> {
        let key = self.root.canonicalize()?;
        let registry = LEASES.get_or_init(Mutex::default);
        let find = || -> Result<Option<Arc<Lease>>, CasError> {
            Ok(registry
                .lock()
                .map_err(|_| CasError::LockPoisoned)?
                .get(&key)
                .and_then(Weak::upgrade))
        };
        if let Some(lease) = find()? {
            return Ok(CasLease { _lease: lease });
        }
        // 等待 OS 锁时不持有 registry，否则其他线程的嵌套获取可能死锁。
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(key.join(".gc.lock"))?;
        #[cfg(feature = "test-hooks")]
        match fs4::FileExt::try_lock_shared(&file) {
            Ok(()) => {}
            Err(fs4::TryLockError::WouldBlock) => {
                crate::test_signal("use-blocked");
                fs4::FileExt::lock_shared(&file)?;
            }
            Err(fs4::TryLockError::Error(error)) => return Err(error.into()),
        }
        #[cfg(not(feature = "test-hooks"))]
        fs4::FileExt::lock_shared(&file)?;
        let lease = Arc::new(Lease(file));
        let mut entries = registry.lock().map_err(|_| CasError::LockPoisoned)?;
        if let Some(existing) = entries.get(&key).and_then(Weak::upgrade) {
            return Ok(CasLease { _lease: existing });
        }
        entries.retain(|_, value| value.strong_count() > 0);
        entries.insert(key, Arc::downgrade(&lease));
        Ok(CasLease { _lease: lease })
    }

    pub(super) fn gc_exclusive(&self) -> Result<ProcessLock, CasError> {
        #[cfg(feature = "test-hooks")]
        {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(self.root.join(".gc.lock"))?;
            match fs4::FileExt::try_lock(&file) {
                Ok(()) => return Ok(ProcessLock(file)),
                Err(fs4::TryLockError::WouldBlock) => crate::test_signal("gc-blocked"),
                Err(fs4::TryLockError::Error(error)) => return Err(error.into()),
            }
            fs4::FileExt::lock(&file)?;
            Ok(ProcessLock(file))
        }
        #[cfg(not(feature = "test-hooks"))]
        ProcessLock::acquire(self.root.join(".gc.lock"))
    }
}
