public class AL207 {
    Integer a, b; // expect: AL207
    Integer c;
    void m() {
        String x = 'a', y = 'b'; // expect: AL207
        String p = 'a',
               q = 'b';
        for (Integer i = 0, j = 1; i < j; i++) { } // expect: AL207
        for (Integer i = 0; i < 1; i++) { }
    }
}
