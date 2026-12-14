public class AL301 {
    void m(Boolean a, Boolean b, Boolean c, Boolean d) {
        if (a) {
            if (b) {
                if (c) { // expect: AL301
                    if (d) { }
                }
            } else if (c) {
                if (d) { } // expect: AL301
            }
        }
        if (a) { } else if (b) { } else if (c) { } else if (d) { }
        // Like PMD, an else branch doesn't nest deeper.
        if (a) {
            if (b) {
            } else {
                if (c) { }
                if (d) {
                    if (a) { } // expect: AL301
                }
            }
        }
    }
}
