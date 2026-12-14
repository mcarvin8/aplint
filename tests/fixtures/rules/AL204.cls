public class AL204 {
    void m(Boolean x) {
        if (x) { doIt(); } else doIt(); // expect: AL204
        if (x) { doIt(); } else if (!x) { doIt(); } else { doIt(); }
        if (x) { doIt(); } else if (!x) { doIt(); }
        if (x) doIt(); // expect: AL204
        if (x) doIt(); else doIt(); // expect: AL204, AL204
        if (x) { doIt(); } else if (!x) doIt(); // expect: AL204
        if (x) ;
    }
}
