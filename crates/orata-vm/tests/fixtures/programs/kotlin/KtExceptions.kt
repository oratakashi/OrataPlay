@file:JvmName("KtExceptions")

class Gagal(message: String) : Exception(message)

fun parse(text: String): Int = try {
    text.toInt()
} catch (e: NumberFormatException) {
    -1
} finally {
    println("parse $text")
}

fun attempt(block: () -> Unit) {
    try {
        block()
    } catch (e: Gagal) {
        println("Gagal ${e.message}")
    } catch (e: IllegalArgumentException) {
        println("argumen ${e.message}")
    } catch (e: IllegalStateException) {
        println("keadaan ${e.message}")
    } catch (e: NullPointerException) {
        println("NPE")
    } catch (e: IndexOutOfBoundsException) {
        println("indeks")
    }
}

fun main() {
    println(parse("12") + parse("x"))
    attempt { require(1 > 2) { "satu tidak lebih besar" } }
    attempt { check(false) { "belum siap" } }
    attempt { error("berhenti") }
    attempt { throw Gagal("sengaja") }
    attempt {
        val nothing: String? = null
        println(nothing!!.length)
    }
    attempt { println(listOf(1)[3]) }
    val result = runCatching { 10 / 0 }
    println(result.isFailure)
    println(result.exceptionOrNull() is ArithmeticException)
    println(result.getOrDefault(-7))
    println(runCatching { "ok" }.getOrNull())
}
