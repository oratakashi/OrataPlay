import java.util.ArrayList;
import java.util.List;
import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.IntBinaryOperator;
import java.util.function.Predicate;
import java.util.function.Supplier;

public class Lambdas {
    interface Shape {
        String draw();
    }

    static class Counter {
        int count;

        void bump() {
            count++;
        }
    }

    static int triple(int x) {
        return x * 3;
    }

    static <T> List<T> keep(List<T> values, Predicate<T> test) {
        List<T> out = new ArrayList<>();
        values.forEach(v -> {
            if (test.test(v)) {
                out.add(v);
            }
        });
        return out;
    }

    public static void main(String[] args) {
        int offset = 10;
        Function<Integer, Integer> add = x -> x + offset;
        Function<Integer, Integer> triple = Lambdas::triple;
        System.out.println(add.apply(triple.apply(4)));
        IntBinaryOperator gcd = new IntBinaryOperator() {
            public int applyAsInt(int a, int b) {
                return b == 0 ? a : applyAsInt(b, a % b);
            }
        };
        System.out.println(gcd.applyAsInt(1071, 462));
        BiFunction<String, String, Boolean> starts = String::startsWith;
        System.out.println(starts.apply("orataplay", "orata"));
        String text = "bound";
        Supplier<Integer> length = text::length;
        System.out.println(length.get());
        Supplier<Counter> make = Counter::new;
        Counter counter = make.get();
        Runnable bump = counter::bump;
        bump.run();
        bump.run();
        System.out.println(counter.count);
        List<String> words = new ArrayList<>();
        words.add("a");
        words.add("bbb");
        words.add("cc");
        words.add("dddd");
        int limit = 2;
        System.out.println(keep(words, w -> w.length() > limit));
        words.removeIf(w -> w.length() % 2 == 0);
        System.out.println(words);
        Shape shape = () -> "kotak";
        System.out.println(shape.draw());
    }
}
