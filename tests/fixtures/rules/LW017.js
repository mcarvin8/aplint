import { getRecord as load, updateRecord } from 'lightning/uiRecordApi';
import { CartAdapter } from 'commerce/cartApi';
import { getInfo } from 'experience/siteApi';
import query from '@salesforce/apex/Accounts.query';
class Panel {
    @wire(load, { recordId: '$id' }) row;
    @wire(CartAdapter) cart;
    @wire(getInfo) info;
    @other(load) wrong; // expect: LW017
    @wire(query, { value: load }) invalid; // expect: LW017
}
load(); // expect: LW017
wire(load); // expect: LW017
const ref = CartAdapter; // expect: LW017
use(getInfo); // expect: LW017
updateRecord({});
query();
function local(load) { return load(); }

class Mixed {
    @wire(query, load) second; // expect: LW017
}
import { getRecord as unrestricted } from 'lightning/custom';
unrestricted();

// Exercise every restricted Lightning export in the pinned Salesforce preset.
import {
    executeQuery,
    getActions,
    getAnalyticsLimits,
    getDataConnector,
    getDataConnectors,
    getDataConnectorSourceFields,
    getDataConnectorSourceObject,
    getDataConnectorSourceObjectDataPreviewWithFields,
    getDataConnectorStatus,
    getDataConnectorTypes,
    getDataflowJob,
    getDataflowJobNode,
    getDataflowJobNodes,
    getDataflowJobs,
    getDataflows,
    getDataset,
    getDatasets,
    getDatasetVersion,
    getDatasetVersions,
    getDependencies,
    getRecipe,
    getRecipeNotification,
    getRecipes,
    getReplicatedDataset,
    getReplicatedDatasets,
    getReplicatedFields,
    getSchedule,
    getSecurityCoverageDatasetVersion,
    getWaveFolders,
    getWaveTemplate,
    getWaveTemplateConfig,
    getWaveTemplateReleaseNotes,
    getWaveTemplates,
    getXmd,
} from 'lightning/analyticsWaveApi';
use(executeQuery); // expect: LW017
use(getActions); // expect: LW017
use(getAnalyticsLimits); // expect: LW017
use(getDataConnector); // expect: LW017
use(getDataConnectors); // expect: LW017
use(getDataConnectorSourceFields); // expect: LW017
use(getDataConnectorSourceObject); // expect: LW017
use(getDataConnectorSourceObjectDataPreviewWithFields); // expect: LW017
use(getDataConnectorStatus); // expect: LW017
use(getDataConnectorTypes); // expect: LW017
use(getDataflowJob); // expect: LW017
use(getDataflowJobNode); // expect: LW017
use(getDataflowJobNodes); // expect: LW017
use(getDataflowJobs); // expect: LW017
use(getDataflows); // expect: LW017
use(getDataset); // expect: LW017
use(getDatasets); // expect: LW017
use(getDatasetVersion); // expect: LW017
use(getDatasetVersions); // expect: LW017
use(getDependencies); // expect: LW017
use(getRecipe); // expect: LW017
use(getRecipeNotification); // expect: LW017
use(getRecipes); // expect: LW017
use(getReplicatedDataset); // expect: LW017
use(getReplicatedDatasets); // expect: LW017
use(getReplicatedFields); // expect: LW017
use(getSchedule); // expect: LW017
use(getSecurityCoverageDatasetVersion); // expect: LW017
use(getWaveFolders); // expect: LW017
use(getWaveTemplate); // expect: LW017
use(getWaveTemplateConfig); // expect: LW017
use(getWaveTemplateReleaseNotes); // expect: LW017
use(getWaveTemplates); // expect: LW017
use(getXmd); // expect: LW017
import {
    MessageContext,
} from 'lightning/messageService';
use(MessageContext); // expect: LW017
import {
    CurrentPageReference,
} from 'lightning/navigation';
use(CurrentPageReference); // expect: LW017
import {
    getNavItems,
} from 'lightning/uiAppsApi';
use(getNavItems); // expect: LW017
import {
    getListUi,
} from 'lightning/uiListApi';
use(getListUi); // expect: LW017
import {
    getListInfoByName,
    getListInfosByName,
} from 'lightning/uiListsApi';
use(getListInfoByName); // expect: LW017
use(getListInfosByName); // expect: LW017
import {
    getObjectInfo,
    getObjectInfos,
    getPicklistValues,
    getPicklistValuesByRecordType,
} from 'lightning/uiObjectInfoApi';
use(getObjectInfo); // expect: LW017
use(getObjectInfos); // expect: LW017
use(getPicklistValues); // expect: LW017
use(getPicklistValuesByRecordType); // expect: LW017
import {
    getRecord,
    getRecords,
    getRecordCreateDefaults,
    getRecordUi,
} from 'lightning/uiRecordApi';
use(getRecord); // expect: LW017
use(getRecords); // expect: LW017
use(getRecordCreateDefaults); // expect: LW017
use(getRecordUi); // expect: LW017
import {
    getRelatedListCount,
    getRelatedListInfo,
    getRelatedListInfoBatch,
    getRelatedListRecords,
    getRelatedListRecordsBatch,
    getRelatedListsInfo,
} from 'lightning/uiRelatedListApi';
use(getRelatedListCount); // expect: LW017
use(getRelatedListInfo); // expect: LW017
use(getRelatedListInfoBatch); // expect: LW017
use(getRelatedListRecords); // expect: LW017
use(getRelatedListRecordsBatch); // expect: LW017
use(getRelatedListsInfo); // expect: LW017
