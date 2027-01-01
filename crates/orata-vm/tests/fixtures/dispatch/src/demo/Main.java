package demo;

import base.Base;
import base.Widened;

/**
 * Setiap baris keluaran: kelas objek, tipe statis, method, dan kelas yang implementasinya
 * berjalan. Keluaran JVM menjadi jawaban untuk linker.
 */
public class Main {
    interface Top { default String name() { return "demo/Main$Top"; } default String top() { return "demo/Main$Top"; } }
    interface Left extends Top { @Override default String name() { return "demo/Main$Left"; } }
    interface Right extends Top {}
    interface Shape { String area(); default String kind() { return "demo/Main$Shape"; } }
    interface Solid extends Shape { @Override default String area() { return "demo/Main$Solid"; } }

    static class Diamond implements Left, Right {}
    static class Reverse implements Right, Left {}
    static abstract class Figure implements Shape {}
    static class Square extends Figure { @Override public String area() { return "demo/Main$Square"; } }
    static class Cube extends Square implements Solid {}
    static class Ball extends Figure implements Solid {}
    static class Named { public String kind() { return "demo/Main$Named"; } }
    static class Inherited extends Named implements Solid {}

    static class Child extends Base {
        String hidden() { return "demo/Main$Child"; }
        @Override public String who() { return "demo/Main$Child"; }
        @Override protected String guarded() { return "demo/Main$Child"; }
        String upper() { return super.who(); }
    }
    static class Wide extends Widened {
        @Override public String hidden() { return "demo/Main$Wide"; }
    }

    private static void line(String receiver, String type, String method, String result) {
        System.out.println(receiver + " " + type + " " + method + " " + result);
    }

    public static void main(String[] args) {
        line("demo/Main$Diamond", "demo/Main$Top", "name", ((Top) new Diamond()).name());
        line("demo/Main$Diamond", "demo/Main$Diamond", "name", new Diamond().name());
        line("demo/Main$Diamond", "demo/Main$Diamond", "top", new Diamond().top());
        line("demo/Main$Reverse", "demo/Main$Top", "name", ((Top) new Reverse()).name());
        line("demo/Main$Square", "demo/Main$Shape", "area", ((Shape) new Square()).area());
        line("demo/Main$Square", "demo/Main$Figure", "kind", new Square().kind());
        line("demo/Main$Cube", "demo/Main$Shape", "area", ((Shape) new Cube()).area());
        line("demo/Main$Cube", "demo/Main$Solid", "area", ((Solid) new Cube()).area());
        line("demo/Main$Ball", "demo/Main$Figure", "area", new Ball().area());
        line("demo/Main$Inherited", "demo/Main$Shape", "kind", ((Shape) new Inherited()).kind());
        line("demo/Main$Child", "base/Base", "who", ((Base) new Child()).who());
        line("demo/Main$Child", "demo/Main$Child", "guarded", new Child().guarded());
        line("demo/Main$Child", "base/Base", "hidden", Base.callHidden(new Child()));
        line("demo/Main$Child", "demo/Main$Child", "hidden", new Child().hidden());
        line("demo/Main$Wide", "base/Base", "hidden", Base.callHidden(new Wide()));
        line("demo/Main$Wide", "base/Widened", "hidden", ((Widened) new Wide()).hidden());
    }
}
