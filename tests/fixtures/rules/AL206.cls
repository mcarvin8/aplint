public class AL206 {
    void m(Boolean x) {
        while (x) x = next(); // expect: AL206
        while (x) { x = next(); }
        do { x = next(); } while (x);
    }
}
