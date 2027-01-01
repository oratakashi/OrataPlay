@file:JvmName("KtThreads")

import kotlin.concurrent.thread

class Account {
    private var balance = 0
    @Synchronized fun deposit(amount: Int) {
        balance += amount
    }
    @Synchronized fun balance() = balance
}

fun main() {
    val account = Account()
    val lock = Any()
    var ticks = 0
    val workers = List(4) {
        thread {
            repeat(5000) {
                account.deposit(1)
                synchronized(lock) { ticks++ }
            }
        }
    }
    workers.forEach { it.join() }
    println("${account.balance()} $ticks")
}
