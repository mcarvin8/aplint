public class AL402 {
    void m() {
        Id a = '001000000000001'; // expect: AL402
        Id b = '001000000000001AAA'; // expect: AL402
        String c = '001000000000001ZZZ';
        String d = 'hello world 123';
    }
}
