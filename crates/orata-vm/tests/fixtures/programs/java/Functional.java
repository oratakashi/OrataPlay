import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;
import java.util.function.IntFunction;
import java.util.function.IntUnaryOperator;
import java.util.function.Supplier;
import java.util.function.UnaryOperator;

public class Functional {
    interface Recursive {
        long apply(Recursive self, int n);
    }

    static <T> T lazily(boolean use, Supplier<T> value, T fallback) {
        return use ? value.get() : fallback;
    }

    static Function<Integer, Function<Integer, Integer>> adder() {
        return a -> b -> a + b;
    }

    public static void main(String[] args) {
        System.out.println(adder().apply(3).apply(4));
        Recursive factorial = (self, n) -> n <= 1 ? 1 : n * self.apply(self, n - 1);
        System.out.println(factorial.apply(factorial, 15));
        List<Supplier<String>> later = new ArrayList<>();
        for (String word : new String[] {"satu", "dua"}) {
            later.add(() -> word.toUpperCase());
        }
        for (Supplier<String> supplier : later) {
            System.out.println(supplier.get());
        }
        System.out.println(lazily(false, () -> {
            System.out.println("tidak boleh dihitung");
            return "a";
        }, "cadangan"));
        IntUnaryOperator twice = x -> x * 2;
        IntFunction<String> show = n -> "n=" + twice.applyAsInt(n);
        System.out.println(show.apply(21));
        UnaryOperator<String> exclaim = s -> s + "!";
        System.out.println(exclaim.apply(exclaim.apply("hei")));
    }
}
