@RestResource(urlMapping='/x/*')
global with sharing class AL105_rest {
    @HttpGet global static String get() { return ''; }
}
