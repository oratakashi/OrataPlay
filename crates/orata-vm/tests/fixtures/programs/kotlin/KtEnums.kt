@file:JvmName("KtEnums")

enum class Planet(val mass: Double) {
    MERKURIUS(0.055), BUMI(1.0), YUPITER(317.8);

    fun heavier() = entries.filter { it.mass > mass }
}

fun main() {
    for (planet in Planet.entries) println("${planet.ordinal} ${planet.name} ${planet.mass} ${planet.heavier()}")
    println(Planet.valueOf("BUMI") > Planet.MERKURIUS)
    println(Planet.values().size)
    println(
        when (Planet.valueOf("YUPITER")) {
            Planet.YUPITER -> "raksasa"
            else -> "batu"
        },
    )
    println(runCatching { Planet.valueOf("PLUTO") }.isFailure)
}
