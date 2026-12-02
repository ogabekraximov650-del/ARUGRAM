package uz.arumedia.app

/** Katta faylni 18 MiB bo'laklarga bo'lish va AES-128-CTR hisoblagichi (ARUMEDIATV `vd` tizimi bilan bir xil sxema). Sof mantiq — testlanadi. */
object Chunks {
    /** 18 MiB = 16 ga karrali: shifrni fayldagi istalgan bo'lak boshidan ochish mumkin. */
    const val SIZE: Long = 18L * 1024 * 1024
    const val MAX_FILE: Long = 2L * 1024 * 1024 * 1024

    /** Muqova shifri hisoblagichi videoniki bilan to'qnashmasligi uchun juda uzoq joydan boshlanadi (bir kalit, bir hisoblagich ikki marta ishlatilmaydi). */
    const val COVER_OFFSET: Long = 1L shl 40
    const val COVER_MAX = 256 * 1024

    fun count(size: Long, chunk: Long = SIZE): Long = (size + chunk - 1) / chunk

    fun length(size: Long, i: Long, chunk: Long = SIZE): Long = minOf(chunk, size - i * chunk)

    /** CTR boshlang'ich IV: nol IV + `offsetBytes / 16` (128 bitli big-endian hisoblagich, pastki 8 bayt yetarli). */
    fun ctrIv(offsetBytes: Long): ByteArray {
        var block = offsetBytes / 16
        val iv = ByteArray(16)
        for (k in 15 downTo 8) {
            iv[k] = (block and 0xFF).toByte()
            block = block ushr 8
        }
        return iv
    }

    fun hex(b: ByteArray): String = b.joinToString("") { "%02x".format(it) }
}
