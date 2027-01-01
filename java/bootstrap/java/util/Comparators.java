package java.util;

import java.util.function.Function;
import java.util.function.ToIntFunction;

final class Comparators {
    static final class Natural implements Comparator<Comparable<Object>> {
        static final Natural INSTANCE = new Natural();

        public int compare(Comparable<Object> a, Comparable<Object> b) {
            return a.compareTo(b);
        }
    }

    static final class Reversed<T> implements Comparator<T> {
        private final Comparator<T> order;

        Reversed(Comparator<T> order) {
            this.order = order;
        }

        public int compare(T a, T b) {
            return order.compare(b, a);
        }

        public Comparator<T> reversed() {
            return order;
        }
    }

    static final class Then<T> implements Comparator<T> {
        private final Comparator<T> first;
        private final Comparator<? super T> next;

        Then(Comparator<T> first, Comparator<? super T> next) {
            this.first = first;
            this.next = next;
        }

        public int compare(T a, T b) {
            int result = first.compare(a, b);
            return result != 0 ? result : next.compare(a, b);
        }
    }

    static final class ByKey<T, U extends Comparable<? super U>> implements Comparator<T> {
        private final Function<? super T, ? extends U> key;

        ByKey(Function<? super T, ? extends U> key) {
            this.key = key;
        }

        public int compare(T a, T b) {
            return key.apply(a).compareTo(key.apply(b));
        }
    }

    static final class ByInt<T> implements Comparator<T> {
        private final ToIntFunction<? super T> key;

        ByInt(ToIntFunction<? super T> key) {
            this.key = key;
        }

        public int compare(T a, T b) {
            return Integer.compare(key.applyAsInt(a), key.applyAsInt(b));
        }
    }
}
