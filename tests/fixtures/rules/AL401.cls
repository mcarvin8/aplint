public class AL401 {
    void m() {
        try { doIt(); } catch (Exception e) { } // expect: AL401
        try { doIt(); } catch (Exception e) { /* only a comment */ } // expect: AL401
        try { doIt(); } catch (Exception e) { log(e); }
        try { doIt(); } catch (Exception ignored) { }
        try { doIt(); } catch (Exception expected) { }
    }
}
