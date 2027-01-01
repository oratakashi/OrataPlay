@file:JvmName("KtLambdas")

inline fun repeatTimes(n: Int, block: (Int) -> Unit) {
    for (i in 0 until n) block(i)
}

fun find(values: List<Int>): Int {
    values.forEach { if (it > 2) return it }
    return -1
}

fun counter(): () -> Int {
    var count = 0
    return { ++count }
}

fun apply2(a: Int, b: Int, op: (Int, Int) -> Int) = op(a, b)

fun square(x: Int) = x * x

fun main() {
    var total = 0
    repeatTimes(5) { total += it }
    println(total)
    println(find(listOf(1, 2, 3, 4)))
    val next = counter()
    next()
    next()
    println(next())
    println(apply2(6, 7) { x, y -> x * y })
    println(apply2(20, 4, Int::div))
    val operations: Map<String, (Int) -> Int> = mapOf("double" to { x -> x * 2 }, "square" to ::square)
    for ((name, operation) in operations) println("$name ${operation(9)}")
    val compose = { f: (Int) -> Int, g: (Int) -> Int -> { x: Int -> g(f(x)) } }
    println(compose(::square) { it + 1 }(5))
    val label = listOf(1, 2, 3).map label@{
        if (it == 2) return@label "dua"
        it.toString()
    }
    println(label)
}
