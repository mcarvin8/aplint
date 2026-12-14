public class AL405 {
    void m(Boolean x) {
        while (x) { } // expect: AL405
        while (x); // expect: AL405
        while (x) { x = next(); }
    }
}
