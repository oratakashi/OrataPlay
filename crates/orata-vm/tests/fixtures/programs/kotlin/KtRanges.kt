@file:JvmName("KtRanges")

fun classify(n: Int) = when {
    n < 0 -> "negatif"
    n == 0 -> "nol"
    n in 1..9 -> "satuan"
    n !in 10..99 -> "besar"
    else -> "puluhan"
}

fun main() {
    for (i in 10 downTo 1 step 3) print("$i ")
    println()
    for (i in 0 until 10 step 4) print("$i ")
    println()
    println(('a'..'e').toList())
    println((5L..8L).sum())
    println(listOf(-1, 0, 5, 42, 100).map(::classify))
    println((1..10).reversed().filter { it % 2 == 0 })
    println(7.coerceIn(1, 5))
    println(maxOf(3, 9, 4) to minOf(2.5, 1.5))
    loop@ for (i in 1..5) {
        for (j in 1..5) {
            if (j > i) continue@loop
            if (i == 4) break@loop
            print("$i$j ")
        }
    }
    println()
}
