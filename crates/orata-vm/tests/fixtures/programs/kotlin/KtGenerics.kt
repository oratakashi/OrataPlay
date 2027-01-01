@file:JvmName("KtGenerics")

class Box<out T>(private val value: T) {
    fun get(): T = value
}

class Sink<in T> {
    private val items = mutableListOf<Any?>()
    fun put(value: T) {
        items.add(value)
    }
    fun size() = items.size
}

inline fun <reified T> pick(values: List<Any>): List<T> = values.filterIsInstance<T>()

fun <T : Comparable<T>> largest(vararg values: T): T {
    var best = values[0]
    for (v in values) if (v > best) best = v
    return best
}

interface Stack<T> {
    fun push(item: T)
    fun pop(): T?
    fun pushAll(vararg items: T) {
        for (item in items) push(item)
    }
}

class ListStack<T> : Stack<T> {
    private val items = ArrayDeque<T>()
    override fun push(item: T) = items.addLast(item)
    override fun pop(): T? = items.removeLastOrNull()
}

fun main() {
    val box: Box<Any> = Box("isi")
    println(box.get())
    val sink: Sink<String> = Sink<Any>()
    sink.put("a")
    println(sink.size())
    val mixed = listOf<Any>(1, "dua", 3, 4.0, "lima")
    println(pick<String>(mixed))
    println(pick<Int>(mixed))
    println(largest(3, 9, 2))
    println(largest("pir", "apel"))
    val stack = ListStack<Int>()
    stack.pushAll(1, 2, 3)
    while (true) println(stack.pop() ?: break)
}
