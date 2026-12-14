public class AL203 {
    void m(Boolean x) {
        if (x) doIt(); // expect: AL203
        if (x) { doIt(); }
        if (x) { doIt(); } else if (!x) doIt(); // expect: AL203
    }
}
