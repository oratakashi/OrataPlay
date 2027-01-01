@file:JvmName("KtSequences")

fun main() {
    val squares = generateSequence(1) { it + 1 }.map { it * it }
    println(squares.filter { it % 2 == 1 }.take(5).toList())
    var evaluated = 0
    val first = (1..100).asSequence().map { evaluated++; it * 3 }.first { it > 10 }
    println("$first setelah $evaluated")
    println((1..10).asSequence().takeWhile { it < 5 }.sumOf { it })
    val words = sequenceOf("a", "bb", "cc", "ddd")
    println(words.groupBy { it.length })
    println(words.distinctBy { it.length }.joinToString("|"))
    println(sequence { yield(1); yieldAll(listOf(2, 3)); yield(4) }.map { it * 10 }.toList())
}
