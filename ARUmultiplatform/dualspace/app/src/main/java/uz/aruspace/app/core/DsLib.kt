package uz.aruspace.app.core

import com.sun.jna.Library
import com.sun.jna.Pointer

/** `libds_core.so` C funksiyalari (rust/src/lib.rs). `Pointer` — Rust'ning `*mut c_char` javobi; `ds_free_string` bilan bo'shatiladi. */
@Suppress("FunctionName")
interface DsLib : Library {
    fun ds_version(): Pointer?
    fun ds_parse_apk(path: String): Pointer?
    fun ds_install(apk: String, root: String, abisJson: String): Pointer?
    fun ds_list(root: String): Pointer?
    fun ds_remove(root: String, pkg: String): Pointer?
    fun ds_clear_data(root: String, pkg: String): Pointer?
    fun ds_free_string(p: Pointer?)
}
