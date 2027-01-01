@file:JvmName("KtStrings")

fun main() {
    val name = "OrataPlay"
    val version = 3
    println("nama $name versi ${version + 1}, panjang ${name.length}")
    println(name.uppercase() + " " + name.lowercase())
    println("a,b,,c".split(","))
    println("  rapi  ".trim() + "|")
    println("7".padStart(3, '0') + "x".padEnd(3, '.') + "|")
    println(name.reversed())
    println(buildString {
        for (i in 1..5) append(i).append(';')
        deleteCharAt(length - 1)
    })
    println(name.chunked(3))
    println(name.substringBefore('a') + " " + name.substringAfter("Pl"))
    println(name.count { it.isUpperCase() })
    println(name.filter { it.isLowerCase() })
    println(name.indexOf("ta") to name.lastIndexOf('a'))
    println("123".toInt() + "4.5".toDouble())
    println("abc".toIntOrNull())
    println(name.repeat(2))
    println("baris1\nbaris2".lines())
    println(name.startsWith("Ora") && name.endsWith("Play"))
    println(name.replace("a", "@"))
    println('A' + 2)
    println(name.toCharArray().sorted().joinToString(""))
}
