public class AL404 {
    void m(Boolean x) {
        if (x) { } // expect: AL404
        if (x) { /* todo */ } // expect: AL404
        if (x) { doIt(); }
    }
}
