import java.util.ArrayDeque;
import java.util.Deque;

public class Deques {
    public static void main(String[] args) {
        String[] grid = {"S..#....", ".#.#.##.", ".#...#..", ".####...", "......#E"};
        int rows = grid.length, cols = grid[0].length();
        int[][] distance = new int[rows][cols];
        Deque<int[]> queue = new ArrayDeque<>();
        queue.add(new int[] {0, 0});
        distance[0][0] = 1;
        int[][] moves = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};
        while (!queue.isEmpty()) {
            int[] at = queue.poll();
            for (int[] move : moves) {
                int r = at[0] + move[0], c = at[1] + move[1];
                if (r >= 0 && r < rows && c >= 0 && c < cols && grid[r].charAt(c) != '#' && distance[r][c] == 0) {
                    distance[r][c] = distance[at[0]][at[1]] + 1;
                    queue.add(new int[] {r, c});
                }
            }
        }
        System.out.println(distance[rows - 1][cols - 1] - 1);
        Deque<Character> stack = new ArrayDeque<>();
        for (char ch : "{[()()]}".toCharArray()) {
            if ("([{".indexOf(ch) >= 0) {
                stack.push(ch);
            } else {
                System.out.print(stack.pop());
            }
        }
        System.out.println(" " + stack.isEmpty());
    }
}
