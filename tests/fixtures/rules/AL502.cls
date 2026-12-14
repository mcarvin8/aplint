public class AL502 {
    void m() {
        System.debug('x'); // expect: AL502
        system.DEBUG(LoggingLevel.INFO, 'x'); // expect: AL502
        Logger.debug('x');
    }
}
