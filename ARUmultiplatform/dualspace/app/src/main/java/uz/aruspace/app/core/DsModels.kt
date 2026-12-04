package uz.aruspace.app.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// UZ: Rust yadrosi (`rust/src/*.rs`) qaytaradigan JSON bilan BIR XIL tuzilma. Mosligini `golden_*.json` testi kafolatlaydi.
// EN: Same shape as the JSON returned by the Rust core. The `golden_*.json` test keeps both sides in sync.

@Serializable
data class Cert(val source: String, val sha1: String, val sha256: String)

@Serializable
data class Component(
    val kind: String,
    val name: String,
    val exported: Boolean? = null,
    val process: String? = null,
    val authorities: String? = null,
    val launcher: Boolean = false,
)

@Serializable
data class Manifest(
    @SerialName("package") val packageName: String,
    @SerialName("version_code") val versionCode: Long = 0,
    @SerialName("version_name") val versionName: String = "",
    @SerialName("min_sdk") val minSdk: Long = 0,
    @SerialName("target_sdk") val targetSdk: Long = 0,
    @SerialName("shared_user_id") val sharedUserId: String? = null,
    @SerialName("application_class") val applicationClass: String? = null,
    val label: String? = null,
    val process: String? = null,
    @SerialName("extract_native_libs") val extractNativeLibs: Boolean? = null,
    val permissions: List<String> = emptyList(),
    val components: List<Component> = emptyList(),
)

@Serializable
data class ApkInfo(
    val manifest: Manifest,
    @SerialName("available_abis") val availableAbis: List<String> = emptyList(),
    val certs: List<Cert> = emptyList(),
    @SerialName("size_bytes") val sizeBytes: Long = 0,
    val sha256: String = "",
)

@Serializable
data class InstalledPackage(
    @SerialName("package") val packageName: String,
    @SerialName("version_code") val versionCode: Long = 0,
    @SerialName("version_name") val versionName: String = "",
    @SerialName("min_sdk") val minSdk: Long = 0,
    @SerialName("target_sdk") val targetSdk: Long = 0,
    val abi: String? = null,
    @SerialName("available_abis") val availableAbis: List<String> = emptyList(),
    @SerialName("native_libs") val nativeLibs: List<String> = emptyList(),
    @SerialName("size_bytes") val sizeBytes: Long = 0,
    val sha256: String = "",
    @SerialName("installed_at") val installedAt: Long = 0,
    @SerialName("launcher_activity") val launcherActivity: String? = null,
    @SerialName("application_class") val applicationClass: String? = null,
    val permissions: List<String> = emptyList(),
    val components: Int = 0,
    @SerialName("cert_sha1") val certSha1: String? = null,
    @SerialName("cert_sha256") val certSha256: String? = null,
)

/** Yadro chaqiruvi natijasi. / Result of a core call. */
sealed interface DsResult<out T> {
    data class Ok<T>(val value: T) : DsResult<T>
    data class Err(val message: String) : DsResult<Nothing>
}
