public with sharing class AL606 {
    void m(String password, String sessionId, String userName) {
        Configuration.disableTriggerCRUDSecurity(); // expect: AL606
        System.debug(LoggingLevel.INFO, password); // expect: AL606
        System.debug('token: ' + accessToken); // expect: AL606
        System.debug(sessionId);
        System.debug(userName);
    }
}
