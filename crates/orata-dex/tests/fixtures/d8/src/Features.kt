package fixture

sealed interface Shape { val name: String get() = "bentuk" }
data class Circle(val radius: Double) : Shape
data class Rect(val width: Float, val height: Float) : Shape { override val name = "persegi" }
enum class Level { LOW, MID, HIGH }

inline fun <T> measured(block: () -> T): T = try { block() } finally { Counter.calls++ }

object Counter { @JvmField var calls = 0L; val table = intArrayOf(1, -2, 300_000, Int.MIN_VALUE) }

class Features(private val seed: Long) {
    private val lock = Any()
    @Volatile private var flag = false
    lateinit var text: String

    fun area(shape: Shape): Double = when (shape) {
        is Circle -> Math.PI * shape.radius * shape.radius
        is Rect -> (shape.width * shape.height).toDouble()
    }

    fun word(value: String): Int = when (value) { "satu" -> 1; "dua" -> 2; "halo \"é\" 😀\n" -> 3; else -> -1 }

    fun sparse(value: Int) = when (value) { -5000 -> 'a'; 0 -> 'b'; 77 -> 'c'; 1_000_000 -> 'd'; else -> 'z' }

    fun packed(level: Level) = when (level) { Level.LOW -> 10; Level.MID -> 20; Level.HIGH -> 30 }

    fun numbers(a: Int, b: Long, c: Float, d: Double, s: Short, y: Byte): Double {
        var x = a * 31 + s / 7 - (y.toInt() and 0xf) xor (a ushr 3) or (a shl 2)
        x = x.inv() % 100 - -x
        val l = (b + x) * seed / 3L % 1_000_000_007L shl 5 xor b.inv() and -b ushr a shr 1
        val f = c * 1.5f - x / c % 3f + l.toFloat() - -c
        val e = d / 2.0 + f - l.toDouble() % d * 1e300 - -d
        if (f > c || e <= d && l != b) return e - f.toLong() + e.toInt() + e.toLong() + f.toInt()
        return x.toByte().toDouble() + x.toChar().code + x.toShort() + l.toInt() + e.toFloat()
    }

    fun arrays(size: Int): Int {
        val z = BooleanArray(size); val b = ByteArray(size); val c = CharArray(size); val s = ShortArray(size)
        val l = longArrayOf(1, 2, 3); val d = doubleArrayOf(0.1, 0.2); val o = arrayOf("x", null, text)
        for (i in 0 until size) { z[i] = i % 2 == 0; b[i] = i.toByte(); c[i] = 'q'; s[i] = b[i].toShort() }
        o[1] = o[0]; l[0] += l[1]; d[0] = d[1]
        return z.count { it } + b.sum() + c.size + s[0] + l.size + d.size + o.size + Counter.table[2]
    }

    fun guarded(action: (Int) -> String): String = synchronized(lock) {
        try { flag = true; action(1) }
        catch (e: IllegalStateException) { e.message ?: "kosong" }
        catch (e: RuntimeException) { throw IllegalArgumentException("gagal", e) }
        finally { flag = false }
    }

    fun flow(items: List<Any?>): String = measured {
        items.asSequence().filterIsInstance<String>().map { it + seed }.filter { it.length > 2 }.joinToString { it.uppercase() }
    }

    fun many(a: Long, b: Long, c: Double, d: String, e: Int): Long = many(b, a, c * 2, d + e, e - 1) + (d as Any).hashCode()
}
