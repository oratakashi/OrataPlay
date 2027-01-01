@file:JvmName("KtSealed")

sealed class Expr {
    data class Number(val value: Int) : Expr()
    data class Add(val left: Expr, val right: Expr) : Expr()
    data class Mul(val left: Expr, val right: Expr) : Expr()
    object Zero : Expr() {
        override fun toString() = "Zero"
    }
}

fun eval(e: Expr): Int = when (e) {
    is Expr.Number -> e.value
    is Expr.Add -> eval(e.left) + eval(e.right)
    is Expr.Mul -> eval(e.left) * eval(e.right)
    Expr.Zero -> 0
}

object Registry {
    private val names = mutableListOf<String>()

    init {
        println("Registry dibuat")
    }

    fun add(name: String): Int {
        names.add(name)
        return names.size
    }
}

class Id private constructor(val value: Int) {
    companion object {
        private var last = 0
        fun next() = Id(++last)
    }
}

fun main() {
    val e = Expr.Add(Expr.Number(2), Expr.Mul(Expr.Number(3), Expr.Number(4)))
    println(eval(e))
    println(e)
    println(eval(Expr.Zero).toString() + " " + Expr.Zero)
    println("sebelum")
    println(Registry.add("a") + Registry.add("b"))
    println(listOf(Id.next(), Id.next()).map { it.value })
}
