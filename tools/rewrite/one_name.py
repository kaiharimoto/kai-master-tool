#!/usr/bin/env python3
"""A folder on a disk that has one file for `Notes` and `notes`, as Windows' and a Mac's are, where Linux has none such: a file is
found by its name in any capitals, and keeps the ones it was given (docs/rust/BUGS.md, B1064). For two_years.py's --one-name.

    one_name.py <the folder it is kept in> <where it is mounted>

It wants libfuse 2 and fusepy's fuse.py (pip download fusepy; its folder in PYTHONPATH), and root or fusermount."""
import errno
import os
import sys

from fuse import FUSE, FuseOSError, Operations


class OneName(Operations):
    def __init__(self, root):
        self.root = os.path.realpath(root)

    def at(self, path):
        """Where `path` is: each part by its own name, else by one that differs in capitals alone, else where it would be made."""
        at = self.root
        for name in path.strip("/").split("/"):
            if not name:
                continue
            if not os.path.lexists(f"{at}/{name}"):
                try:
                    name = next((n for n in os.listdir(at) if n.lower() == name.lower()), name)
                except OSError:
                    pass
            at = f"{at}/{name}"
        return at

    def __call__(self, op, path, *args):
        try:
            return getattr(self, op)(path, *args) if hasattr(self, op) else super().__call__(op, path, *args)
        except OSError as why:
            raise FuseOSError(why.errno or errno.EIO)

    def access(self, path, mode):
        if not os.access(self.at(path), mode):
            raise FuseOSError(errno.EACCES if os.path.lexists(self.at(path)) else errno.ENOENT)

    def getattr(self, path, fh=None):
        st = os.lstat(self.at(path))
        said = {k: getattr(st, k) for k in ("st_gid", "st_mode", "st_nlink", "st_size", "st_uid", "st_blocks")}
        return {**said, "st_atime": st.st_atime_ns, "st_mtime": st.st_mtime_ns, "st_ctime": st.st_ctime_ns}

    def readdir(self, path, fh):
        return [".", "..", *os.listdir(self.at(path))]

    def mkdir(self, path, mode):
        os.mkdir(self.at(path), mode)

    def rmdir(self, path):
        os.rmdir(self.at(path))

    def unlink(self, path):
        os.unlink(self.at(path))

    def rename(self, old, new):
        was, there = self.at(old), self.at(new)
        named = f"{os.path.dirname(there)}/{os.path.basename(new)}"
        if there != was:
            os.replace(was, there)
        if there != named:
            os.rename(there if there != was else was, named)

    def chmod(self, path, mode):
        os.chmod(self.at(path), mode)

    def chown(self, path, uid, gid):
        os.chown(self.at(path), uid, gid)

    def utimens(self, path, times=None):
        os.utime(self.at(path), ns=times) if times else os.utime(self.at(path))

    def statfs(self, path):
        st = os.statvfs(self.root)
        return {k: getattr(st, k) for k in ("f_bavail", "f_bfree", "f_blocks", "f_bsize", "f_favail", "f_ffree", "f_files", "f_flag", "f_frsize", "f_namemax")}

    def open(self, path, flags):
        # The kernel asks for what lies between when it keeps a page: nothing is opened for writing alone, or for the end.
        flags &= ~(os.O_APPEND | os.O_WRONLY | os.O_RDWR) if flags & (os.O_WRONLY | os.O_RDWR) else ~0
        return os.open(self.at(path), flags | os.O_RDWR if os.access(self.at(path), os.W_OK) else flags)

    def create(self, path, mode, fi=None):
        return os.open(self.at(path), os.O_RDWR | os.O_CREAT, mode)

    def read(self, path, size, offset, fh):
        return os.pread(fh, size, offset)

    def write(self, path, data, offset, fh):
        return os.pwrite(fh, data, offset)

    def truncate(self, path, length, fh=None):
        os.truncate(self.at(path) if fh is None else fh, length)

    def flush(self, path, fh):
        return 0

    def release(self, path, fh):
        os.close(fh)

    def fsync(self, path, datasync, fh):
        return 0


if __name__ == "__main__":
    OneName.use_ns = True
    FUSE(OneName(sys.argv[1]), sys.argv[2], foreground=True, nothreads=True, raw_fi=False, hard_remove=True,
         entry_timeout=0, attr_timeout=0, negative_timeout=0, big_writes=True, use_ino=False)
