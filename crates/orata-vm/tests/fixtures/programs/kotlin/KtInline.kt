@file:JvmName("KtInline")

inline fun measure(label: String, block: () -> Int): Int {
    println("mulai $label")
    return block().also { println("hasil $it") }
}

inline fun run2(crossinline first: () -> Unit, noinline second: () -> String): () -> String {
    val wrapper = Runnable { first() }
    wrapper.run()
    return second
}

inline fun <reified T> typeOnly(value: Any): String = if (value is T) "cocok" else "beda"

class Config {
    var name = ""
    var size = 0
}

fun build(setup: Config.() -> Unit) = Config().apply(setup)

fun main() {
    println(measure("tambah") { 2 + 3 })
    println(run2({ println("pertama") }) { "kedua" }())
    println(typeOnly<String>("x") + " " + typeOnly<Int>("x"))
    val config = build {
        name = "uji"
        size = 3
    }
    println("${config.name} ${config.size}")
    println("abc".let { it + it }.run { length })
    println(with(StringBuilder()) {
        append("a")
        append(1)
        toString()
    })
    println(5.takeIf { it > 3 }?.times(2) ?: 0)
    println(5.takeUnless { it > 3 } ?: "kosong")
}
