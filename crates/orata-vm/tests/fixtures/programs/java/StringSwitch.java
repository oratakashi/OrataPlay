public class StringSwitch {
    enum Day { MON, TUE, WED, THU }

    static int code(String word) {
        switch (word) {
            case "Aa": return 1;
            case "BB": return 2;
            case "hello": return 3;
            case "": return 4;
            default: return -1;
        }
    }

    static String mood(Day day) {
        switch (day) {
            case MON: return "berat";
            case TUE:
            case WED: return "biasa";
            default: return "hampir";
        }
    }

    public static void main(String[] args) {
        for (String word : new String[] {"Aa", "BB", "hello", "", "Ab"}) {
            System.out.println("[" + word + "] " + code(word) + " " + word.hashCode());
        }
        for (Day day : Day.values()) {
            System.out.println(day + " " + mood(day));
        }
    }
}
