@file:JvmName("KtInheritance")

interface Greeter {
    val greeting: String
    fun greet(name: String) = "$greeting, $name"
}

class Polite : Greeter {
    override val greeting = "Selamat pagi"
}

class Logged(private val inner: Greeter) : Greeter by inner {
    var calls = 0
    override fun greet(name: String): String {
        calls++
        return "[$calls] " + inner.greet(name)
    }
}

open class Animal(val name: String) {
    open fun sound() = "..."
    override fun toString() = "$name berkata ${sound()}"
}

class Dog : Animal("Anjing") {
    override fun sound() = "guk"
}

fun String.shout() = uppercase() + "!"

val List<Int>.secondOrZero: Int
    get() = if (size > 1) this[1] else 0

val expensive: String by lazy {
    println("menghitung")
    "hasil"
}

fun main() {
    val greeter = Logged(Polite())
    println(greeter.greet("Ani"))
    println(greeter.greet("Bo"))
    println(listOf(Animal("Ikan"), Dog()))
    println("hai".shout())
    println(listOf(4, 5).secondOrZero)
    println("sebelum lazy")
    println(expensive + " " + expensive)
}
