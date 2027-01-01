import java.util.ArrayDeque;
import java.util.Deque;

public class Handoff {
    static final class Channel {
        private final Deque<Integer> items = new ArrayDeque<>();

        synchronized void put(int value) throws InterruptedException {
            while (items.size() >= 3) {
                wait();
            }
            items.addLast(value);
            notifyAll();
        }

        synchronized int take() throws InterruptedException {
            while (items.isEmpty()) {
                wait();
            }
            notifyAll();
            return items.removeFirst();
        }
    }

    public static void main(String[] args) throws InterruptedException {
        Channel channel = new Channel();
        Thread producer = new Thread(() -> {
            try {
                for (int i = 1; i <= 50; i++) {
                    channel.put(i);
                }
                channel.put(-1);
            } catch (InterruptedException e) {
                System.out.println("terputus");
            }
        });
        producer.start();
        int sum = 0;
        for (int value = channel.take(); value >= 0; value = channel.take()) {
            sum += value;
        }
        producer.join();
        System.out.println(sum);
    }
}
