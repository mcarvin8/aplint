public class AL406 {
    void m() {
        try { } catch (Exception e) { log(e); } // expect: AL406
        try { doIt(); } finally { } // expect: AL406
        try { doIt(); } finally { cleanup(); }
    }
}
