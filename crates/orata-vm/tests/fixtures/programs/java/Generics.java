import java.util.ArrayList;
import java.util.List;

public class Generics {
    static final class Pair<A, B> {
        final A first;
        final B second;

        Pair(A first, B second) {
            this.first = first;
            this.second = second;
        }

        Pair<B, A> swap() {
            return new Pair<>(second, first);
        }

        public String toString() {
            return "(" + first + ", " + second + ")";
        }
    }

    static class Stack<T> {
        private final List<T> items = new ArrayList<>();

        void push(T item) {
            items.add(item);
        }

        T pop() {
            return items.remove(items.size() - 1);
        }

        boolean isEmpty() {
            return items.isEmpty();
        }
    }

    static <T extends Comparable<? super T>> T max(List<? extends T> values) {
        T best = values.get(0);
        for (T value : values) {
            if (value.compareTo(best) > 0) {
                best = value;
            }
        }
        return best;
    }

    static double sum(List<? extends Number> values) {
        double total = 0;
        for (Number value : values) {
            total += value.doubleValue();
        }
        return total;
    }

    public static void main(String[] args) {
        Pair<String, Integer> pair = new Pair<>("umur", 30);
        System.out.println(pair + " " + pair.swap());
        Stack<String> stack = new Stack<>();
        for (String word : "satu dua tiga".split(" ")) {
            stack.push(word);
        }
        while (!stack.isEmpty()) {
            System.out.println(stack.pop());
        }
        List<Integer> numbers = new ArrayList<>();
        for (int i = 0; i < 10; i++) {
            numbers.add((i * 7) % 11);
        }
        System.out.println(max(numbers) + " " + sum(numbers) + " " + numbers);
    }
}
