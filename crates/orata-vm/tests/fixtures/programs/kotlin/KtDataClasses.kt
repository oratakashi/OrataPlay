@file:JvmName("KtDataClasses")

data class Point(val x: Int, val y: Int)

data class User(val name: String, val age: Long, val score: Double, val active: Boolean, val tags: List<String>)

fun main() {
    val a = Point(1, 2)
    val b = a.copy(y = 5)
    println("$a $b ${a == Point(1, 2)} ${a === Point(1, 2)} ${a.hashCode()}")
    val (x, y) = b
    println(x + y)
    val user = User("Sari", 30L, 9.5, true, listOf("admin"))
    println(user)
    println(user.copy(age = 31) == user)
    println(user.hashCode() == user.copy().hashCode())
    val seen = hashSetOf(a, b, Point(1, 2))
    println(seen.size)
    val pairs = listOf("a" to 1, "b" to 2)
    println(pairs)
    println(Triple(1, "dua", 3.0))
}
