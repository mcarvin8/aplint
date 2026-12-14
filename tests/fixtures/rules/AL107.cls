public class AL107 {
    void m() {
        System.debug('x'); // expect: AL107
        System.debug(LoggingLevel.INFO, 'x');
        Logger.debug('x');
    }
}
