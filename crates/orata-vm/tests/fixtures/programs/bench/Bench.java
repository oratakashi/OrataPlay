/** Pembanding kecepatan interpreter untuk Fase 5. Bukan tes: hasilnya waktu. */
public class Bench {
    interface Step {
        int next(int x);
    }

    static final class Add implements Step {
        public int next(int x) {
            return x + 3;
        }
    }

    static final class Node {
        final int value;

        Node(int value) {
            this.value = value;
        }
    }

    static int fib(int n) {
        return n < 2 ? n : fib(n - 1) + fib(n - 2);
    }

    static long arithmetic() {
        long sum = 0;
        for (int i = 0; i < 30_000_000; i++) {
            sum += (i * i) % 7;
        }
        return sum;
    }

    static long sieve() {
        long primes = 0;
        for (int round = 0; round < 5; round++) {
            boolean[] composite = new boolean[1_000_000];
            for (int i = 2; i < composite.length; i++) {
                if (!composite[i]) {
                    primes++;
                    for (long j = (long) i * i; j < composite.length; j += i) {
                        composite[(int) j] = true;
                    }
                }
            }
        }
        return primes;
    }

    static long calls() {
        Step step = new Add();
        int x = 0;
        for (int i = 0; i < 5_000_000; i++) {
            x = step.next(x);
        }
        return x;
    }

    static long allocations() {
        Node[] kept = new Node[1000];
        long sum = 0;
        for (int i = 0; i < 2_000_000; i++) {
            kept[i % kept.length] = new Node(i);
            sum += kept[i % kept.length].value;
        }
        return sum;
    }

    static long strings() {
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 100_000; i++) {
            text.append(i);
        }
        return text.toString().hashCode();
    }

    static void report(String name, long started, long result) {
        System.out.println(name + " " + (System.nanoTime() - started) / 1_000_000 + " ms (" + result + ")");
    }

    public static void main(String[] args) {
        long t = System.nanoTime();
        report("fib(30)", t, fib(30));
        t = System.nanoTime();
        report("aritmetika", t, arithmetic());
        t = System.nanoTime();
        report("sieve", t, sieve());
        t = System.nanoTime();
        report("invoke-interface", t, calls());
        t = System.nanoTime();
        report("alokasi", t, allocations());
        t = System.nanoTime();
        report("string", t, strings());
    }
}
