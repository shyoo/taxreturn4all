//! SHA-256 verification status and fallback downloader for official state blank PDFs.
//!
//! All 76 pinned TY2025 state blank PDFs ship pre-packaged in `forms/official/2025/` for 100%
//! offline export; this module verifies them against pinned [`research/sources/*.toml`] hashes
//! and supports fallback download into `cache_dir` when a bundled file is absent.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::AgentError;

const MAX_PDF_BYTES: usize = 25 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

/// Pinned official blank PDF metadata from `research/sources/*-2025.toml` & `forms/2025/*.fields.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OfficialBlankSpec {
    pub source_id: &'static str,
    pub jurisdiction: &'static str,
    pub form: &'static str,
    pub filename: &'static str,
    pub sha256: &'static str,
    pub url: &'static str,
}

/// Cache presence and SHA-256 verification state for one official blank PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlankCacheEntry {
    pub source_id: String,
    pub jurisdiction: String,
    pub form: String,
    pub filename: String,
    pub sha256: String,
    pub url: String,
    pub cached: bool,
    pub verified: bool,
}

/// All 76 unique `research/cache/*.2025.pdf` official blanks referenced by `forms/2025/*.fields.toml`.
pub const OFFICIAL_BLANKS: &[OfficialBlankSpec] = &[
    OfficialBlankSpec {
        source_id: "aldor.f40_fillable.2025",
        jurisdiction: "al",
        form: "f40",
        filename: "aldor.f40_fillable.2025.pdf",
        sha256: "ffea0ca6b0f313ecd42981f9b4e8f6b73d4b80128bb61f6ee51509f9f56fad31",
        url: "https://www.revenue.alabama.gov/wp-content/uploads/2026/01/25f40.pdf",
    },
    OfficialBlankSpec {
        source_id: "ardfa.ar1000f.2025",
        jurisdiction: "ar",
        form: "f1000f",
        filename: "ardfa.ar1000f.2025.pdf",
        sha256: "30265c7d372966307b6086aca5d95a9918202349a42c126d887ba4e6ec3d86b0",
        url: "https://www.dfa.arkansas.gov/wp-content/uploads/2025_AR1000F_FullYearResidentIndividualIncomeTaxReturn_1.pdf",
    },
    OfficialBlankSpec {
        source_id: "azdor.f140.2025",
        jurisdiction: "az",
        form: "f140",
        filename: "azdor.f140.2025.pdf",
        sha256: "2acdda2a07ab46d7f6bd701618e63d1af8d45ac7921c38572a740940437edf84",
        url: "https://azdor.gov/sites/default/files/document/FORMS_INDIVIDUAL_2025_140_f.pdf",
    },
    OfficialBlankSpec {
        source_id: "ftb.f540nr.2025",
        jurisdiction: "ca",
        form: "f540nr",
        filename: "ftb.f540nr.2025.pdf",
        sha256: "00c5c7491e5a1dec521e8ae70b29b47558f1a81325674956319b468631c93c0b",
        url: "https://www.ftb.ca.gov/forms/2025/2025-540nr.pdf",
    },
    OfficialBlankSpec {
        source_id: "ftb.schcanr.2025",
        jurisdiction: "ca",
        form: "schcanr",
        filename: "ftb.schcanr.2025.pdf",
        sha256: "b9a0db9f466b80907a9082bc2cae6fde78f60ba065f1d2a782889fa1198b1bad",
        url: "https://www.ftb.ca.gov/forms/2025/2025-540nr-ca.pdf",
    },
    OfficialBlankSpec {
        source_id: "codor.dr0104.2025",
        jurisdiction: "co",
        form: "dr0104",
        filename: "codor.dr0104.2025.pdf",
        sha256: "6deb6c181848797505c80ffc351ee973778cbb834ba18ea7007f78fa26ecb49c",
        url: "https://tax.colorado.gov/sites/tax/files/documents/DR0104_2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "ctdrs.f1040.2025",
        jurisdiction: "ct",
        form: "f1040",
        filename: "ctdrs.f1040.2025.pdf",
        sha256: "fadbe2acfd629a61c59266fd5d5f80cb0f717da556203b8cd73f6ae49d538b9b",
        url: "https://portal.ct.gov/-/media/drs/forms/2025/income/ct-1040_1225.pdf",
    },
    OfficialBlankSpec {
        source_id: "dc-otr.d40_fillable.2025",
        jurisdiction: "dc",
        form: "d40",
        filename: "dc-otr.d40_fillable.2025.pdf",
        sha256: "bb8898a4fc8fb3895e24b34343dc604dd880e40ca77f35bc9366994b5ab2698e",
        url: "https://otr.cfo.dc.gov/sites/default/files/dc/sites/otr/publication/attachments/2025_D40_Form_0002_030526.pdf",
    },
    OfficialBlankSpec {
        source_id: "dc-otr.schi_fillable.2025",
        jurisdiction: "dc",
        form: "schi",
        filename: "dc-otr.schi_fillable.2025.pdf",
        sha256: "6899c94f1577ddb99331b6d983577829360e93556c8077fcef2a24e10b1e8c8d",
        url: "https://otr.cfo.dc.gov/sites/default/files/dc/sites/otr/publication/attachments/2025_Schedule_I_0002_021226.pdf",
    },
    OfficialBlankSpec {
        source_id: "dc-otr.schs_fillable.2025",
        jurisdiction: "dc",
        form: "schs",
        filename: "dc-otr.schs_fillable.2025.pdf",
        sha256: "0af0dac638f0d02369ace4271f631d6a27f37e9ef76315318481259404a605cb",
        url: "https://otr.cfo.dc.gov/sites/default/files/dc/sites/otr/publication/attachments/2025_Schedule_S_0002_030526.pdf",
    },
    OfficialBlankSpec {
        source_id: "dedor.pitres.2025",
        jurisdiction: "de",
        form: "pitres",
        filename: "dedor.pitres.2025.pdf",
        sha256: "7b7ae51e2ede914167ced0c7278c4896e02612f40913545aa722befe078145da",
        url: "https://revenuefiles.delaware.gov/2025/PITForms_Instructions/PIT-RES_2025-01_PaperInteractiveIPM.pdf",
    },
    OfficialBlankSpec {
        source_id: "dedor.pitrss.2025",
        jurisdiction: "de",
        form: "pitrss",
        filename: "dedor.pitrss.2025.pdf",
        sha256: "21ae137e29a014c98d73afb822957d0b902ea7c38bccabc2c49c06fd882175ae",
        url: "https://revenuefiles.delaware.gov/2025/PITForms_Instructions/PIT-RSS_2025-01_PaperInteractiveIPM.pdf",
    },
    OfficialBlankSpec {
        source_id: "gador.f500_fillable.2025",
        jurisdiction: "ga",
        form: "f500",
        filename: "gador.f500_fillable.2025.pdf",
        sha256: "2005eee0532dc6f0ed1dd5bb6f768867a8f915034aa036cfa80a6ba6d36c890b",
        url: "https://apps.dor.ga.gov/FillableFormsV2/webpdf/examples/2025GA500.pdf",
    },
    OfficialBlankSpec {
        source_id: "hidotax.blank.n11.2025",
        jurisdiction: "hi",
        form: "n11",
        filename: "hidotax.blank.n11.2025.pdf",
        sha256: "e0e707e1d2b3c58ec1e7bc837fce54ec87e61b8933fd2795dd8014147692b999",
        url: "https://files.hawaii.gov/tax/forms/2025/n11_f.pdf",
    },
    OfficialBlankSpec {
        source_id: "ia-dor.ia1040_fillable.2025",
        jurisdiction: "ia",
        form: "ia1040",
        filename: "ia-dor.ia1040_fillable.2025.pdf",
        sha256: "623a3d5afbcec87d74d3596c426ae3bab109304af23efe02dc165544a3cd2f6b",
        url: "https://revenue.iowa.gov/media/4401/download?inline",
    },
    OfficialBlankSpec {
        source_id: "idstc.f40.2025",
        jurisdiction: "id",
        form: "f40",
        filename: "idstc.f40.2025.pdf",
        sha256: "3b6c5eebad4bdc1c0eef4df2dcc476cd756e019817bc7d13dc01b096b8895a9e",
        url: "https://tax.idaho.gov/wp-content/uploads/forms/EFO00089/EFO00089_03-02-2026.pdf",
    },
    OfficialBlankSpec {
        source_id: "ildor.il1040.2025",
        jurisdiction: "il",
        form: "il1040",
        filename: "ildor.il1040.2025.pdf",
        sha256: "7af662f99b31f6aa0d00df5ae93c2a50c4c15e01a0c1dcf5f722fc0bde0799cd",
        url: "https://tax.illinois.gov/content/dam/soi/en/web/tax/forms/incometax/documents/currentyear/individual/il-1040.pdf",
    },
    OfficialBlankSpec {
        source_id: "in-dor.it40.2025",
        jurisdiction: "in",
        form: "it40",
        filename: "in-dor.it40.2025.pdf",
        sha256: "0b5d74cffea1dc758eff500a8d74bf020b53b977b57e04b12ce344316234b785",
        url: "https://forms.in.gov/Download.aspx?id=16914",
    },
    OfficialBlankSpec {
        source_id: "ksdor.k40.2025",
        jurisdiction: "ks",
        form: "k40",
        filename: "ksdor.k40.2025.pdf",
        sha256: "dfff7caae33d2527ae9655f562a3469835556cc6ec6ab40297641caf10379fdb",
        url: "https://www.ksrevenue.gov/pdf/k-4025.pdf",
    },
    OfficialBlankSpec {
        source_id: "ky-dor.f740.2025",
        jurisdiction: "ky",
        form: "f740",
        filename: "ky-dor.f740.2025.pdf",
        sha256: "cb68242eb8351dcd909425cd8edc032ef3169f7eaa86f17fa3ac6c1cb4136ca2",
        url: "https://revenue.ky.gov/Forms/740%20(2025).pdf",
    },
    OfficialBlankSpec {
        source_id: "la-ldor.it540.2025",
        jurisdiction: "la",
        form: "it540",
        filename: "la-ldor.it540.2025.pdf",
        sha256: "e6b029c3a113b55f308c4b58fc1d67b5f4eb26079b2247290483fa9673a0cd09",
        url: "https://dam.ldr.la.gov/taxforms/IT540WEB-BC-2025-F.pdf",
    },
    OfficialBlankSpec {
        source_id: "ma-dor.form1.2025",
        jurisdiction: "ma",
        form: "f1",
        filename: "ma-dor.form1.2025.pdf",
        sha256: "0bb62498fda14b515084b83fb4467f379f17d08a712f6390b1cd2fceecb04a07",
        url: "https://www.mass.gov/doc/2025-form-1-massachusetts-resident-income-tax-return/download",
    },
    OfficialBlankSpec {
        source_id: "md-comptroller.f502.2025",
        jurisdiction: "md",
        form: "f502",
        filename: "md-comptroller.f502.2025.pdf",
        sha256: "4f4d604f27cf6995cbab58b7650fd812c0e4ccc9f8d899f04261ded5a04a24cf",
        url: "https://www.marylandcomptroller.gov/content/dam/mdcomp/tax/forms/2025/502.pdf",
    },
    OfficialBlankSpec {
        source_id: "memrs.f1040me.2025",
        jurisdiction: "me",
        form: "f1040me",
        filename: "memrs.f1040me.2025.pdf",
        sha256: "6692450e683dc565a1f6605ce76eebb9244cbee7f02151943f603391593be197",
        url: "https://www.maine.gov/revenue/sites/maine.gov.revenue/files/inline-files/25_1040ME_fillable.pdf",
    },
    OfficialBlankSpec {
        source_id: "mi-treasury.f4884.2025",
        jurisdiction: "mi",
        form: "f4884",
        filename: "mi-treasury.f4884.2025.pdf",
        sha256: "3cb88697f42032c8dbb710724e7ad58aff70dd51414a7667626345075a535054",
        url: "https://www.michigan.gov/taxes/-/media/Project/Websites/taxes/Forms/IIT/TY2025/4884.pdf",
    },
    OfficialBlankSpec {
        source_id: "mi-treasury.mi1040.2025",
        jurisdiction: "mi",
        form: "mi1040",
        filename: "mi-treasury.mi1040.2025.pdf",
        sha256: "98e6d52b88e412a5d51529bc3144bd137eb24554e30c918f63fdcf82cf9cd01c",
        url: "https://www.michigan.gov/taxes/-/media/Project/Websites/taxes/Forms/IIT/TY2025/MI-1040.pdf",
    },
    OfficialBlankSpec {
        source_id: "mi-treasury.schedule1.2025",
        jurisdiction: "mi",
        form: "sch1",
        filename: "mi-treasury.schedule1.2025.pdf",
        sha256: "6f3879625d686cd56feb20068a587cd13be0914cffca01a9ad8bada81850cc8c",
        url: "https://www.michigan.gov/taxes/-/media/Project/Websites/taxes/Forms/IIT/TY2025/Schedule-1.pdf",
    },
    OfficialBlankSpec {
        source_id: "mi-treasury.schedulew.2025",
        jurisdiction: "mi",
        form: "schedulew",
        filename: "mi-treasury.schedulew.2025.pdf",
        sha256: "4166fb180ec8baae5cf4d83bbb2c3f5a3845727eb22f23b38836add49a46ca8c",
        url: "https://www.michigan.gov/taxes/-/media/Project/Websites/taxes/Forms/IIT/TY2025/Schedule-W.pdf",
    },
    OfficialBlankSpec {
        source_id: "mn-dor.m1.2025",
        jurisdiction: "mn",
        form: "m1",
        filename: "mn-dor.m1.2025.pdf",
        sha256: "6207b7b0ecbcf5d87effd4ead8f3c6e326b6807997b9b0ffe79bb755d115f268",
        url: "https://www.revenue.state.mn.us/sites/default/files/2026-03/m1-25.pdf",
    },
    OfficialBlankSpec {
        source_id: "modor.f1040.2025",
        jurisdiction: "mo",
        form: "f1040",
        filename: "modor.f1040.2025.pdf",
        sha256: "c92027c7f6245b67ecee1b626163b3e51a8fea03562d08d5342aaad4491fa6d6",
        url: "https://dor.mo.gov/forms/MO-1040%20Print%20Only_2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "ms-dor.f80-105.2025",
        jurisdiction: "ms",
        form: "f80105",
        filename: "ms-dor.f80-105.2025.pdf",
        sha256: "57fa91016bf72d1ad734b83528985d8ea0a85501e4a0dbf1f44db83c6827d4fa",
        url: "https://www.dor.ms.gov/sites/default/files/tax-forms/individual/80105258%201.pdf",
    },
    OfficialBlankSpec {
        source_id: "mtdor.f2.2025",
        jurisdiction: "mt",
        form: "f2",
        filename: "mtdor.f2.2025.pdf",
        sha256: "4671aef667749732670c07fd51cbeed6bc824dc6466cfe19597787b3d6ba2b37",
        url: "https://revenue.mt.gov/files/Forms/Montana-Individual-Income-Tax-Return-Form-2/2025_Montana_Individual_Income_Tax_Return_Form_2.pdf",
    },
    OfficialBlankSpec {
        source_id: "mtdor.sch1.2025",
        jurisdiction: "mt",
        form: "sch1",
        filename: "mtdor.sch1.2025.pdf",
        sha256: "8c2f3e591b1c280ad982562c0108e9f74b6618bd756a8b7f23e8f4d870ebd850",
        url: "https://revenue.mt.gov/files/Forms/Montana-Individual-Income-Tax-Return-Form-2/Form_2_2025_Schedule_I.pdf",
    },
    OfficialBlankSpec {
        source_id: "nc-dor.d400.2025",
        jurisdiction: "nc",
        form: "d400",
        filename: "nc-dor.d400.2025.pdf",
        sha256: "2bf6e0b44e628a05cc401d22f7cf6f8c7b39db529d345f4bcf7d93ccfe170d63",
        url: "https://www.ncdor.gov/2025-d-400-web-filled-version/open",
    },
    OfficialBlankSpec {
        source_id: "nc-dor.d400-scha.2025",
        jurisdiction: "nc",
        form: "d400scha",
        filename: "nc-dor.d400-scha.2025.pdf",
        sha256: "f8b7869a40f8f3ca717bf57ba830e708fa58a8ed1972ae6e11fdfd8b3cd9929f",
        url: "https://www.ncdor.gov/2025-d-400-schedule-web-fill-version/open",
    },
    OfficialBlankSpec {
        source_id: "nc-dor.d400-schs.2025",
        jurisdiction: "nc",
        form: "d400schs",
        filename: "nc-dor.d400-schs.2025.pdf",
        sha256: "69f5c9f6f4b84a875855a5136d68dbed7face370c26df533c0938210df79bc01",
        url: "https://www.ncdor.gov/2025-d-400-schedule-s-web-fill-version/open",
    },
    OfficialBlankSpec {
        source_id: "nd-stc.nd1.2025",
        jurisdiction: "nd",
        form: "nd1",
        filename: "nd-stc.nd1.2025.pdf",
        sha256: "e7c35d515b7b1e101bef3ceb04cd8363d5df3e44da19654982b8f26bfeed83da",
        url: "https://www.tax.nd.gov/sites/www/files/documents/forms/individual/2025-iit/28702-form-nd-1-2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "nedor.f1040n.2025",
        jurisdiction: "ne",
        form: "f1040n",
        filename: "nedor.f1040n.2025.pdf",
        sha256: "db5850008b04901cce2a467707cc8db19e0f9194548d610247403ae8a9e078a3",
        url: "https://revenue.nebraska.gov/sites/default/files/doc/tax-forms/2025/f_1040N.pdf",
    },
    OfficialBlankSpec {
        source_id: "nm-trd.pit1.2025",
        jurisdiction: "nm",
        form: "pit1",
        filename: "nm-trd.pit1.2025.pdf",
        sha256: "70a37142468c02661f871cb53030a86fa3666492bfb94a09ea8fa801f2a08e03",
        url: "https://klvg4oyd4j.execute-api.us-west-2.amazonaws.com/prod/PublicFiles/34821a9573ca43e7b06dfad20f5183fd/1acb11d0-7e9e-4ff9-8c45-a28d9bfc9150/2025pit-1.pdf",
    },
    OfficialBlankSpec {
        source_id: "nj-dot.nj1040.2025",
        jurisdiction: "nj",
        form: "nj1040",
        filename: "nj-dot.nj1040.2025.pdf",
        sha256: "3d15ad99f3ced62a38eb53c25bd53830a0b9e3927abcb75030ef06ec4c7eb6a3",
        url: "https://www.nj.gov/treasury/taxation/pdf/other_forms/tgi-ee/2025/1040.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it1099r.2025",
        jurisdiction: "ny",
        form: "it1099r",
        filename: "nys.blank.it1099r.2025.pdf",
        sha256: "6e84cedfa3033bcc6e4020184ae22256ab92f1f19eecae0e41e566eab9eab97e",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it1099r_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it112r.2025",
        jurisdiction: "ny",
        form: "it112r",
        filename: "nys.blank.it112r.2025.pdf",
        sha256: "eadefeaab85bdafb823a33e83031d238b4d737a84c8ca469cfac35e2110af185",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it112r_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it196.2025",
        jurisdiction: "ny",
        form: "it196",
        filename: "nys.blank.it196.2025.pdf",
        sha256: "da2499c378a91509fbd0edd8ad3451076f64c2ced649d651c8fea3234a5c9f15",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it196_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it2.2025",
        jurisdiction: "ny",
        form: "it2",
        filename: "nys.blank.it2.2025.pdf",
        sha256: "45f6a7b5e67511c3a72c8c3416edd752f37574222240b2830abe59d02bf03901",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it2_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it201.2025",
        jurisdiction: "ny",
        form: "it201",
        filename: "nys.blank.it201.2025.pdf",
        sha256: "cfe63039ffa4374f5fff67b7d2b37c5bdb802211fac55c69386e8f15c20d3e08",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it201_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it201att.2025",
        jurisdiction: "ny",
        form: "it201att",
        filename: "nys.blank.it201att.2025.pdf",
        sha256: "d18cce819f30cbe1eb8917c3cfc78709fe1c8e4c9e0d69d2844dc81adf606ce0",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it201att_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it201v.2025",
        jurisdiction: "ny",
        form: "it201v",
        filename: "nys.blank.it201v.2025.pdf",
        sha256: "4f0ee118454d905b7efc5c985a84c4aab77e40e715c8494aeb43b7912df58e61",
        url: "https://www.tax.ny.gov/pdf/current_forms/it/it201v_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it203.2025",
        jurisdiction: "ny",
        form: "it203",
        filename: "nys.blank.it203.2025.pdf",
        sha256: "a3ded3e726ef2565aa1d63c31527b37b7729723a58b255ca3e3fc5518e77bda9",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it203_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it203att.2025",
        jurisdiction: "ny",
        form: "it203att",
        filename: "nys.blank.it203att.2025.pdf",
        sha256: "c2208b110b302a94e7c9be34f4d12df297110325988967ec2c8bb7bda8dc3282",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it203att_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it203b.2025",
        jurisdiction: "ny",
        form: "it203b",
        filename: "nys.blank.it203b.2025.pdf",
        sha256: "87a053d7d807b9ae1202be31f197e073a34f25bea777b616c8c1f37b81c237ea",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it203b_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it209.2025",
        jurisdiction: "ny",
        form: "it209",
        filename: "nys.blank.it209.2025.pdf",
        sha256: "add54805a9a720ab43a082c4e7dce08c78330ba021c6fe78d7965b10413d7c59",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it209_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it2105-9.2025",
        jurisdiction: "ny",
        form: "it2105_9",
        filename: "nys.blank.it2105-9.2025.pdf",
        sha256: "5e86a7ea75f6f66a3019c03492fdd4836f95fb754feb1623ab006b63ffcf0324",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it2105_9_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it213.2025",
        jurisdiction: "ny",
        form: "it213",
        filename: "nys.blank.it213.2025.pdf",
        sha256: "bec59b0410b4098075161320b945a4d91b34337f79f2090b5ec0f42e32415895",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it213_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it214.2025",
        jurisdiction: "ny",
        form: "it214",
        filename: "nys.blank.it214.2025.pdf",
        sha256: "38708017127e49e7dedf4196cd8f25cf263fbda591ea1fcc2f604779c6aba2be",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it214_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it215.2025",
        jurisdiction: "ny",
        form: "it215",
        filename: "nys.blank.it215.2025.pdf",
        sha256: "a78af9f80c94aa6da2e27f3cbb366582cf65f538d67b070d7d5e0cfe34e787ee",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it215_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it216.2025",
        jurisdiction: "ny",
        form: "it216",
        filename: "nys.blank.it216.2025.pdf",
        sha256: "79ab420915b225cb9c3007c43c3bb825e853ac04d7d31d964cf28e65578b2631",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it216_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it225.2025",
        jurisdiction: "ny",
        form: "it225",
        filename: "nys.blank.it225.2025.pdf",
        sha256: "61a68dd697edb0fe1a55bd38304f7047c8b96092367dc9898b2e39b9c6d240d3",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it225_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it227.2025",
        jurisdiction: "ny",
        form: "it227",
        filename: "nys.blank.it227.2025.pdf",
        sha256: "62711bca8e11329451fedec6aa154c72c010cd827ba5fcb0df5ba3f25868aea9",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it227_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it272.2025",
        jurisdiction: "ny",
        form: "it272",
        filename: "nys.blank.it272.2025.pdf",
        sha256: "df8241fbe6de37fb73250cdafb4c75892a0584a4c4134fb2a7b0429e0066b1b7",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it272_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.it360-1.2025",
        jurisdiction: "ny",
        form: "it360_1",
        filename: "nys.blank.it360-1.2025.pdf",
        sha256: "e302d691172980b3a75bc6335d4b3b93b85dbb550a046781bd9820447e0cdb10",
        url: "https://www.tax.ny.gov/pdf/2025/inc/it360_1_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "nys.blank.y203.2025",
        jurisdiction: "ny",
        form: "y203",
        filename: "nys.blank.y203.2025.pdf",
        sha256: "820576d4d38519f335443d191402fdb63b16a505b55c193531ffd9f2e6c3cc1c",
        url: "https://www.tax.ny.gov/pdf/2025/inc/y203_2025_fill_in.pdf",
    },
    OfficialBlankSpec {
        source_id: "oh-tax.it1040-bundle.2025",
        jurisdiction: "oh",
        form: "it1040",
        filename: "oh-tax.it1040-bundle.2025.pdf",
        sha256: "4e6432e23df3bf181a8e9d7ee5d5bb7e2e96a6a21dd65fa39c625fb8a7e2f57c",
        url: "https://dam.assets.ohio.gov/image/upload/tax.ohio.gov/forms/ohio_individual/individual/2025/1040-bundle-original-fi.pdf",
    },
    OfficialBlankSpec {
        source_id: "ok-otc.f511-pkt.2025",
        jurisdiction: "ok",
        form: "f511",
        filename: "ok-otc.f511-pkt.2025.pdf",
        sha256: "c90cf30381cca6262ec94050acde8db1ee58885360f0af4ec21e045d1cc5a572",
        url: "https://oklahoma.gov/content/dam/ok/en/tax/documents/forms/individuals/past-year/2025/511-Pkt-2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "or-dor.or40.2025",
        jurisdiction: "or",
        form: "or40",
        filename: "or-dor.or40.2025.pdf",
        sha256: "eaa5ca450083c7717e46846ce69d1b71ea64bcc58ae48d7f9c25ed9c8e9a56e6",
        url: "https://www.oregon.gov/dor/forms/FormsPubs/form-or-40_101-040_2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "pa-dor.pa40.2025",
        jurisdiction: "pa",
        form: "pa40",
        filename: "pa-dor.pa40.2025.pdf",
        sha256: "fcd7648601f3ce5a7a258be49c54aa1c604e1c61c1fe9175351451ac6087d8b3",
        url: "https://www.pa.gov/content/dam/copapwp-pagov/en/revenue/documents/formsandpublications/formsforindividuals/pit/documents/2025/2025_pa-40.pdf",
    },
    OfficialBlankSpec {
        source_id: "pr-hacienda.f482_en.2025",
        jurisdiction: "pr",
        form: "f482",
        filename: "pr-hacienda.f482_en.2025.pdf",
        sha256: "176f8fea790caed49e3c16e83f5df954fd44b82735a88b7925bc6c3ba23d7ef0",
        url: "https://hacienda.pr.gov/sites/default/files/individuals_2025_rev._jul_18_25_informative.pdf",
    },
    OfficialBlankSpec {
        source_id: "ri-dot.ri1040.2025",
        jurisdiction: "ri",
        form: "ri1040",
        filename: "ri-dot.ri1040.2025.pdf",
        sha256: "ac024a0d865fd08ca8cc6a907ae78b0aa74a3f3bd3b6c35d845f4294ba4d9f52",
        url: "https://tax.ri.gov/sites/g/files/xkgbur541/files/2026-01/2025_1040WE_w.pdf",
    },
    OfficialBlankSpec {
        source_id: "ri-dot.sch-m.2025",
        jurisdiction: "ri",
        form: "schm",
        filename: "ri-dot.sch-m.2025.pdf",
        sha256: "6a744d347930e67c445b6c81022851a993b0808f157aa6ad7d99a7b25eea0e06",
        url: "https://tax.ri.gov/sites/g/files/xkgbur541/files/2026-01/2025%20RI%20Schedule%20M_w.pdf",
    },
    OfficialBlankSpec {
        source_id: "sc-dor.sc1040.2025",
        jurisdiction: "sc",
        form: "sc1040",
        filename: "sc-dor.sc1040.2025.pdf",
        sha256: "f1cc1b2edf2143fabe5f4e5a1b19226fa2b6029c61e9a833309a92c3d963770a",
        url: "https://dor.sc.gov/sites/dor/files/forms/SC1040_2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "irs.f4562.2025",
        jurisdiction: "us",
        form: "f4562",
        filename: "irs.f4562.2025.pdf",
        sha256: "c05f9d1f5e26b1b21e18b0a13adbbcd3d568bb9f3ca53bd7bba7c795c7799b4a",
        url: "https://www.irs.gov/pub/irs-prior/f4562--2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "irs.f8283.2025",
        jurisdiction: "us",
        form: "f8283",
        filename: "irs.f8283.2025.pdf",
        sha256: "389ab1b7c01b542724092f82a55dd43ab00792770b5254a87c4cd4082d8d4c69",
        url: "https://www.irs.gov/pub/irs-prior/f8283--2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "ut-stc.tc40.2025",
        jurisdiction: "ut",
        form: "tc40",
        filename: "ut-stc.tc40.2025.pdf",
        sha256: "0eac22fb3d1487c465d29a4351d5fe3a29c5a511febd5975e0fc2b6688637cdf",
        url: "https://files.tax.utah.gov/tax/forms/2025/tc-40.pdf",
    },
    OfficialBlankSpec {
        source_id: "va-tax.f760.2025",
        jurisdiction: "va",
        form: "f760",
        filename: "va-tax.f760.2025.pdf",
        sha256: "bb271a15f9ad173ed900bb23dc7d154c0cb2056bdd05957fb25e5faedbc27575",
        url: "https://www.tax.virginia.gov/sites/default/files/taxforms/individual-income-tax/2025/760-2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "vt-tax.in111.2025",
        jurisdiction: "vt",
        form: "in111",
        filename: "vt-tax.in111.2025.pdf",
        sha256: "728c6d2a4f14d9a6c6fd5939e72a954c8c727db42daef4fd74568de6306827fc",
        url: "https://tax.vermont.gov/sites/tax/files/documents/IN-111-2025.pdf",
    },
    OfficialBlankSpec {
        source_id: "wi-dor.blank.form1.2025",
        jurisdiction: "wi",
        form: "form1",
        filename: "wi-dor.blank.form1.2025.pdf",
        sha256: "a9b0d9b75bcb55ec0e20984c28872a893765fea66e0f1edd9a7c47b60ceae14e",
        url: "https://www.revenue.wi.gov/TaxForms2025/2025-Form1f.pdf",
    },
    OfficialBlankSpec {
        source_id: "wv-tax.i_it140.2025",
        jurisdiction: "wv",
        form: "f_it140",
        filename: "wv-tax.i_it140.2025.pdf",
        sha256: "6383bf9748fde18c0469b0eb1b836f4ff6999a2c541bf4e909502a8b3132e0b0",
        url: "https://tax.wv.gov/Documents/PIT/2025/it140.PersonalIncomeTaxFormsAndInstructions.2025.pdf",
    },
];

/// Returns all pinned official blank specs for `jurisdiction` (case-insensitive two-letter code).
pub fn catalog_for_jurisdiction(jurisdiction: &str) -> Vec<&'static OfficialBlankSpec> {
    let jur = jurisdiction.trim().to_ascii_lowercase();
    OFFICIAL_BLANKS
        .iter()
        .filter(|spec| spec.jurisdiction == jur)
        .collect()
}

/// Finds a pinned official blank spec by its `research/sources/*.toml` `source_id`.
pub fn find_blank_spec(source_id: &str) -> Option<&'static OfficialBlankSpec> {
    OFFICIAL_BLANKS
        .iter()
        .find(|spec| spec.source_id == source_id.trim())
}

/// Computes lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Reports presence and SHA-256 verification status for every blank in `jurisdiction`,
/// checking `cache_dir` only.
pub fn list_blank_cache_status(jurisdiction: &str, cache_dir: &Path) -> Vec<BlankCacheEntry> {
    list_blank_cache_status_with_bundled(jurisdiction, cache_dir, None)
}

/// Reports presence and SHA-256 verification status for every blank in `jurisdiction`,
/// preferring pre-packaged files in `bundled_dir` when present and falling back to `cache_dir`.
pub fn list_blank_cache_status_with_bundled(
    jurisdiction: &str,
    cache_dir: &Path,
    bundled_dir: Option<&Path>,
) -> Vec<BlankCacheEntry> {
    catalog_for_jurisdiction(jurisdiction)
        .into_iter()
        .map(|spec| {
            let bundled_status = bundled_dir.and_then(|dir| {
                let bytes = fs::read(dir.join(spec.filename)).ok()?;
                Some(sha256_hex(&bytes) == spec.sha256)
            });
            let (cached, verified) = match bundled_status {
                Some(true) => (true, true),
                other => match fs::read(cache_dir.join(spec.filename)) {
                    Ok(bytes) => (true, sha256_hex(&bytes) == spec.sha256),
                    Err(_) => match other {
                        Some(false) => (true, false),
                        _ => (false, false),
                    },
                },
            };
            BlankCacheEntry {
                source_id: spec.source_id.to_string(),
                jurisdiction: spec.jurisdiction.to_string(),
                form: spec.form.to_string(),
                filename: spec.filename.to_string(),
                sha256: spec.sha256.to_string(),
                url: spec.url.to_string(),
                cached,
                verified,
            }
        })
        .collect()
}

/// Explicitly downloads a pinned official state blank PDF over HTTPS and verifies its SHA-256 digest
/// before placing it in `cache_dir`.
pub fn download_official_blank(source_id: &str, cache_dir: &Path) -> Result<PathBuf, AgentError> {
    let spec = find_blank_spec(source_id).ok_or_else(|| {
        AgentError::Validation(format!("unknown or unpinned official blank {source_id:?}"))
    })?;
    if !spec.url.starts_with("https://") {
        return Err(AgentError::Validation(format!(
            "refusing non-HTTPS URL for pinned blank {}",
            spec.source_id
        )));
    }
    let dest = cache_dir.join(spec.filename);
    if let Ok(existing) = fs::read(&dest)
        && sha256_hex(&existing) == spec.sha256
    {
        return Ok(dest);
    }
    download_and_verify(spec.url, spec.sha256, &dest)
}

pub(crate) fn download_and_verify(
    url: &str,
    expected_sha256: &str,
    dest: &Path,
) -> Result<PathBuf, AgentError> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(DOWNLOAD_TIMEOUT))
        .build();
    let agent: ureq::Agent = config.into();
    let response = agent
        .get(url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        .header("Accept", "application/pdf,application/octet-stream,*/*;q=0.8")
        .header("Accept-Language", "en-US,en;q=0.9")
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(403) => AgentError::Provider(format!(
                "HTTP 403 Forbidden for {url}. Open this URL in your web browser, save the official PDF to {}, and retry export (SHA-256 will be verified automatically).",
                dest.display()
            )),
            other => AgentError::Provider(format!("download failed for {url}: {other}")),
        })?;

    let mut body = Vec::new();
    response
        .into_body()
        .into_reader()
        .take((MAX_PDF_BYTES + 1) as u64)
        .read_to_end(&mut body)
        .map_err(|e| AgentError::Io(format!("reading download stream for {url}: {e}")))?;
    if body.len() > MAX_PDF_BYTES {
        return Err(AgentError::Validation(format!(
            "downloaded blank PDF exceeds {MAX_PDF_BYTES} byte safety limit"
        )));
    }

    let actual_sha = sha256_hex(&body);
    if actual_sha != expected_sha256 {
        return Err(AgentError::Validation(format!(
            "SHA-256 verification failed for {}: expected {expected_sha256}, got {actual_sha}",
            dest.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("blank.pdf")
        )));
    }

    let parent = dest.parent().ok_or_else(|| {
        AgentError::Io(format!(
            "cache destination has no parent directory: {}",
            dest.display()
        ))
    })?;
    fs::create_dir_all(parent).map_err(|e| AgentError::Io(e.to_string()))?;

    let tmp_name = format!(
        ".{}.{}.tmp",
        dest.file_name().and_then(|n| n.to_str()).unwrap_or("blank"),
        std::process::id()
    );
    let tmp_path = parent.join(tmp_name);
    if let Err(e) = fs::write(&tmp_path, &body) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AgentError::Io(e.to_string()));
    }
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    if let Err(e) = fs::rename(&tmp_path, dest) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AgentError::Io(e.to_string()));
    }

    Ok(dest.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    fn serve_once(body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0_u8; 1024];
                let _ = stream.read(&mut req_buf);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/pdf\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/blank.pdf")
    }

    fn serve_status(status_line: &str, body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let status = status_line.to_string();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0_u8; 1024];
                let _ = stream.read(&mut req_buf);
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/blank.pdf")
    }

    #[test]
    fn download_and_verify_reports_manual_hint_on_403() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("ma-dor.form1.2025.pdf");
        let url_403 = serve_status("403 Forbidden", b"forbidden".to_vec());
        let err = download_and_verify(&url_403, &"0".repeat(64), &dest).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("HTTP 403 Forbidden"), "got: {msg}");
        assert!(msg.contains(&url_403), "got: {msg}");
        assert!(msg.contains("ma-dor.form1.2025.pdf"), "got: {msg}");
        assert!(!dest.exists());
    }

    #[test]
    fn download_and_verify_accepts_exact_sha256_and_rejects_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        let payload = b"%PDF-1.7\n% synthetic blank fixture\n".to_vec();
        let good_sha = sha256_hex(&payload);
        let url_ok = serve_once(payload.clone());
        let dest_ok = tmp.path().join("good.pdf");

        let written = download_and_verify(&url_ok, &good_sha, &dest_ok).unwrap();
        assert_eq!(written, dest_ok);
        assert_eq!(fs::read(&dest_ok).unwrap(), payload);

        let url_bad = serve_once(payload);
        let dest_bad = tmp.path().join("bad.pdf");
        let err = download_and_verify(&url_bad, &"0".repeat(64), &dest_bad).unwrap_err();
        assert!(err.to_string().contains("SHA-256 verification failed"));
        assert!(!dest_bad.exists(), "mismatched file must never persist");
        assert!(
            fs::read_dir(tmp.path())
                .unwrap()
                .filter_map(Result::ok)
                .all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")),
            "temp file should be absent on mismatch"
        );
    }

    #[test]
    fn list_cache_status_and_unknown_spec_rejection() {
        let tmp = tempfile::tempdir().unwrap();
        let mi = list_blank_cache_status("MI", tmp.path());
        assert_eq!(mi.len(), 4);
        assert!(mi.iter().all(|e| !e.cached && !e.verified));

        let target = tmp.path().join("mi-treasury.mi1040.2025.pdf");
        fs::write(&target, b"corrupt bytes").unwrap();
        let mi_after = list_blank_cache_status("mi", tmp.path());
        let mi1040 = mi_after.iter().find(|e| e.form == "mi1040").unwrap();
        assert!(mi1040.cached);
        assert!(!mi1040.verified);

        let err = download_official_blank("unknown.fake.form", tmp.path()).unwrap_err();
        assert!(err.to_string().contains("unknown or unpinned"));
    }

    #[test]
    fn embedded_catalog_covers_all_cached_field_maps() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let forms_dir = root.join("forms/2025");
        let mut checked = 0_usize;
        for entry in fs::read_dir(&forms_dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            let val: toml::Value = toml::from_str(&text).unwrap();
            let Some(pdf) = val.get("pdf").and_then(|v| v.as_str()) else {
                continue;
            };
            if let Some(rel) = pdf.strip_prefix("research/cache/") {
                let src = val.get("source").and_then(|v| v.as_str()).unwrap();
                let spec = find_blank_spec(src)
                    .unwrap_or_else(|| panic!("missing blank spec for {src} ({rel})"));
                assert_eq!(spec.filename, rel);
                checked += 1;
            }
        }
        assert!(checked >= 65);
    }

    #[test]
    fn all_official_state_blanks_are_bundled_and_sha256_verified() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bundled_dir = root.join("forms/official/2025");
        assert_eq!(OFFICIAL_BLANKS.len(), 76);
        let mut missing = Vec::new();
        let mut mismatched = Vec::new();
        for spec in OFFICIAL_BLANKS {
            let path = bundled_dir.join(spec.filename);
            match fs::read(&path) {
                Ok(bytes) => {
                    let actual = sha256_hex(&bytes);
                    if actual != spec.sha256 {
                        mismatched.push(format!(
                            "{}: expected {}, got {actual}",
                            spec.filename, spec.sha256
                        ));
                    }
                }
                Err(_) => missing.push(spec.filename),
            }
        }
        assert!(
            missing.is_empty() && mismatched.is_empty(),
            "missing={missing:?}, mismatched={mismatched:?}"
        );
    }
}
