import java.util.Iterator;

public class Inner {
    private int base = 100;

    class Offset {
        int apply(int x) {
            return base + x;
        }
    }

    static class Range implements Iterable<Integer> {
        final int end;

        Range(int end) {
            this.end = end;
        }

        public Iterator<Integer> iterator() {
            return new Iterator<Integer>() {
                int next;

                public boolean hasNext() {
                    return next < end;
                }

                public Integer next() {
                    return next++;
                }
            };
        }
    }

    public static void main(String[] args) {
        Inner outer = new Inner();
        Offset offset = outer.new Offset();
        System.out.println(offset.apply(1));
        outer.base = 200;
        System.out.println(offset.apply(1));
        final int factor = 3;
        class Scale {
            int apply(int x) {
                return x * factor;
            }
        }
        for (int value : new Range(4)) {
            System.out.println(new Scale().apply(value));
        }
        int[] total = {0};
        Runnable add = new Runnable() {
            public void run() {
                total[0] += factor;
            }
        };
        add.run();
        add.run();
        System.out.println(total[0]);
    }
}
