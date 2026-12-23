// Official 2025 IRS Schedule C Principal Business or Professional Activity Codes (NAICS).
// Source: IRS Instructions for Schedule C (Form 1040), 2025 (irs.i1040sc.2025), pp. 18-19.

export interface BusinessCodeEntry {
	code: string;
	description: string;
	category: string;
	keywords?: string;
}

export const BUSINESS_CODES: BusinessCodeEntry[] = [
	{ code: "721310", description: "Rooming & boarding houses, dormitories, & workers' camps", category: "Accommodation & Food Services" },
	{ code: "721210", description: "RV (recreational vehicle) parks & recreational camps", category: "Accommodation & Food Services" },
	{ code: "721100", description: "Traveler accommodation (including hotels, motels, & bed & breakfast inns)", category: "Accommodation & Food Services", keywords: "airbnb vrbo short-term rental bed and breakfast hotel" },
	{ code: "722514", description: "Cafeterias, grill buffets, & buffets", category: "Accommodation & Food Services" },
	{ code: "722410", description: "Drinking places (alcoholic beverages)", category: "Accommodation & Food Services" },
	{ code: "722511", description: "Full-service restaurants", category: "Accommodation & Food Services" },
	{ code: "722513", description: "Limited-service restaurants", category: "Accommodation & Food Services" },
	{ code: "722515", description: "Snack & nonalcoholic beverage bars", category: "Accommodation & Food Services" },
	{ code: "722300", description: "Special food services (including food service contractors & caterers)", category: "Accommodation & Food Services", keywords: "catering caterer private chef meal prep food truck" },
	{ code: "561430", description: "Business service centers (including private mail centers & copy shops)", category: "Administrative & Support Services" },
	{ code: "561740", description: "Carpet & upholstery cleaning services", category: "Administrative & Support Services" },
	{ code: "561440", description: "Collection agencies", category: "Administrative & Support Services" },
	{ code: "561450", description: "Credit bureaus", category: "Administrative & Support Services" },
	{ code: "561410", description: "Document preparation services", category: "Administrative & Support Services" },
	{ code: "561300", description: "Employment services", category: "Administrative & Support Services" },
	{ code: "561710", description: "Exterminating & pest control services", category: "Administrative & Support Services" },
	{ code: "561210", description: "Facilities support (management) services", category: "Administrative & Support Services" },
	{ code: "561600", description: "Investigation & security services", category: "Administrative & Support Services" },
	{ code: "561720", description: "Janitorial services", category: "Administrative & Support Services", keywords: "house cleaning maid cleaner janitorial" },
	{ code: "561730", description: "Landscaping services", category: "Administrative & Support Services", keywords: "lawn care gardening landscaping yard work tree service" },
	{ code: "561110", description: "Office administrative services", category: "Administrative & Support Services", keywords: "virtual assistant admin assistant office management" },
	{ code: "561420", description: "Telephone call centers (including telephone answering services & telemarketing bureaus)", category: "Administrative & Support Services" },
	{ code: "561500", description: "Travel arrangement & reservation services", category: "Administrative & Support Services" },
	{ code: "561490", description: "Other business support services (including repossession services, court reporting, & stenotype services)", category: "Administrative & Support Services" },
	{ code: "561790", description: "Other services to buildings & dwellings", category: "Administrative & Support Services" },
	{ code: "561900", description: "Other support services (including packaging & labeling services, & convention & trade show organizers)", category: "Administrative & Support Services" },
	{ code: "562000", description: "Waste management & remediation services", category: "Administrative & Support Services" },
	{ code: "112900", description: "Animal production (including breeding of cats and dogs)", category: "Agriculture, Forestry, Hunting, & Fishing" },
	{ code: "114110", description: "Fishing", category: "Agriculture, Forestry, Hunting, & Fishing" },
	{ code: "113000", description: "Forestry & logging (including forest nurseries & timber tracts)", category: "Agriculture, Forestry, Hunting, & Fishing" },
	{ code: "114210", description: "Hunting & trapping", category: "Agriculture, Forestry, Hunting, & Fishing" },
	{ code: "115210", description: "Support activities for animal production (including farriers)", category: "Agriculture, Forestry, Hunting, & Fishing" },
	{ code: "115110", description: "Support activities for crop production (including cotton ginning, soil preparation, planting, & cultivating)", category: "Agriculture, Forestry, Hunting, & Fishing" },
	{ code: "115310", description: "Support activities for forestry", category: "Agriculture, Forestry, Hunting, & Fishing" },
	{ code: "713100", description: "Amusement parks & arcades", category: "Arts, Entertainment, & Recreation" },
	{ code: "713200", description: "Gambling industries", category: "Arts, Entertainment, & Recreation" },
	{ code: "713900", description: "Other amusement & recreation services (including golf courses, skiing facilities, marinas, fitness centers, bowling centers, skating rinks, miniature golf courses)", category: "Arts, Entertainment, & Recreation", keywords: "personal trainer fitness yoga pilates gym sports coach golf tennis swim" },
	{ code: "712100", description: "Museums, historical sites, & similar institutions", category: "Arts, Entertainment, & Recreation" },
	{ code: "711410", description: "Agents & managers for artists, athletes, entertainers, & other public figures", category: "Arts, Entertainment, & Recreation" },
	{ code: "711510", description: "Independent artists, writers, & performers", category: "Arts, Entertainment, & Recreation", keywords: "artist writer author blogger youtuber streamer influencer content creator podcaster musician performer actor painter" },
	{ code: "711100", description: "Performing arts companies", category: "Arts, Entertainment, & Recreation" },
	{ code: "711300", description: "Promoters of performing arts, sports, & similar events", category: "Arts, Entertainment, & Recreation" },
	{ code: "711210", description: "Spectator sports (including professional sports clubs & racetrack operations)", category: "Arts, Entertainment, & Recreation" },
	{ code: "236200", description: "Nonresidential building construction", category: "Construction" },
	{ code: "236100", description: "Residential building construction", category: "Construction" },
	{ code: "237310", description: "Highway, street, & bridge construction", category: "Construction" },
	{ code: "237210", description: "Land subdivision", category: "Construction" },
	{ code: "237100", description: "Utility system construction", category: "Construction" },
	{ code: "237990", description: "Other heavy & civil engineering construction", category: "Construction" },
	{ code: "238310", description: "Drywall & insulation contractors", category: "Construction" },
	{ code: "238210", description: "Electrical contractors", category: "Construction", keywords: "electrician electrical" },
	{ code: "238350", description: "Finish carpentry contractors", category: "Construction" },
	{ code: "238330", description: "Flooring contractors", category: "Construction" },
	{ code: "238130", description: "Framing carpentry contractors", category: "Construction" },
	{ code: "238150", description: "Glass & glazing contractors", category: "Construction" },
	{ code: "238140", description: "Masonry contractors", category: "Construction" },
	{ code: "238320", description: "Painting & wall covering contractors", category: "Construction", keywords: "painter house painting" },
	{ code: "238220", description: "Plumbing, heating, & air-conditioning contractors", category: "Construction", keywords: "plumber plumbing hvac heating air conditioning" },
	{ code: "238110", description: "Poured concrete foundation & structure contractors", category: "Construction" },
	{ code: "238160", description: "Roofing contractors", category: "Construction" },
	{ code: "238170", description: "Siding contractors", category: "Construction" },
	{ code: "238910", description: "Site preparation contractors", category: "Construction" },
	{ code: "238120", description: "Structural steel & precast concrete construction contractors", category: "Construction" },
	{ code: "238340", description: "Tile & terrazzo contractors", category: "Construction" },
	{ code: "238290", description: "Other building equipment contractors", category: "Construction" },
	{ code: "238390", description: "Other building finishing contractors", category: "Construction" },
	{ code: "238190", description: "Other foundation, structure, & building exterior contractors", category: "Construction" },
	{ code: "238990", description: "All other specialty trade contractors", category: "Construction" },
	{ code: "611000", description: "Educational services (including schools, colleges, & universities)", category: "Educational Services", keywords: "tutor tutoring piano music lessons violin guitar voice art lessons private instruction teacher teaching coaching test prep sat act math language school" },
	{ code: "522100", description: "Depository credit intermediation (including commercial banking, savings institutions, & credit unions)", category: "Finance & Insurance" },
	{ code: "522200", description: "Nondepository credit intermediation (including sales financing & consumer lending)", category: "Finance & Insurance" },
	{ code: "522300", description: "Activities related to credit intermediation (including loan brokers)", category: "Finance & Insurance" },
	{ code: "524210", description: "Insurance agencies & brokerages", category: "Finance & Insurance" },
	{ code: "524290", description: "Other insurance related activities", category: "Finance & Insurance" },
	{ code: "523160", description: "Commodity contracts intermediation", category: "Finance & Insurance" },
	{ code: "523150", description: "Investment banking & securities intermediation", category: "Finance & Insurance" },
	{ code: "523210", description: "Securities & commodity exchanges", category: "Finance & Insurance" },
	{ code: "523900", description: "Other financial investment activities (including investment advice)", category: "Finance & Insurance" },
	{ code: "621610", description: "Home health care services", category: "Health Care & Social Assistance", keywords: "home health aide caregiver nursing" },
	{ code: "621510", description: "Medical & diagnostic laboratories", category: "Health Care & Social Assistance" },
	{ code: "621310", description: "Offices of chiropractors", category: "Health Care & Social Assistance" },
	{ code: "621210", description: "Offices of dentists", category: "Health Care & Social Assistance" },
	{ code: "621330", description: "Offices of mental health practitioners (except physicians)", category: "Health Care & Social Assistance", keywords: "therapist counselor psychologist mental health lcsw" },
	{ code: "621320", description: "Offices of optometrists", category: "Health Care & Social Assistance" },
	{ code: "621340", description: "Offices of physical therapists, occupational & speech therapists, & audiologists", category: "Health Care & Social Assistance", keywords: "physical therapist occupational therapist speech therapist" },
	{ code: "621111", description: "Offices of physicians (except mental health specialists)", category: "Health Care & Social Assistance" },
	{ code: "621112", description: "Offices of physicians, mental health specialists", category: "Health Care & Social Assistance" },
	{ code: "621391", description: "Offices of podiatrists", category: "Health Care & Social Assistance" },
	{ code: "621399", description: "Offices of all other miscellaneous health practitioners", category: "Health Care & Social Assistance" },
	{ code: "621400", description: "Outpatient care centers", category: "Health Care & Social Assistance" },
	{ code: "621900", description: "Other ambulatory health care services (including ambulance services, blood banks, & organ banks)", category: "Health Care & Social Assistance" },
	{ code: "622000", description: "Hospitals", category: "Health Care & Social Assistance" },
	{ code: "623000", description: "Nursing & residential care facilities", category: "Health Care & Social Assistance" },
	{ code: "624410", description: "Childcare services", category: "Health Care & Social Assistance", keywords: "babysitting babysitter nanny daycare childcare" },
	{ code: "624200", description: "Community food & housing & emergency & other relief services", category: "Health Care & Social Assistance" },
	{ code: "624100", description: "Individual & family services", category: "Health Care & Social Assistance" },
	{ code: "624310", description: "Vocational rehabilitation services", category: "Health Care & Social Assistance" },
	{ code: "513000", description: "Publishing industries", category: "Information" },
	{ code: "516000", description: "Broadcasting & content providers", category: "Information" },
	{ code: "517000", description: "Telecommunications (including wired, wireless, satellite, cable, & other program distribution, resellers, agents, other telecommunications, & internet service providers)", category: "Information" },
	{ code: "518210", description: "Computing infrastructure providers, data processing, web hosting, & related services", category: "Information" },
	{ code: "519200", description: "Web search portals, libraries, archives, & other info. services", category: "Information" },
	{ code: "512100", description: "Motion picture & video industries (except video rental)", category: "Information", keywords: "video production filmmaker videographer editing" },
	{ code: "512200", description: "Sound recording industries", category: "Information", keywords: "audio engineer music production recording studio" },
	{ code: "315000", description: "Apparel mfg.", category: "Manufacturing" },
	{ code: "312000", description: "Beverage & tobacco product mfg.", category: "Manufacturing" },
	{ code: "334000", description: "Computer & electronic product mfg.", category: "Manufacturing" },
	{ code: "335000", description: "Electrical equipment, appliance, & component mfg.", category: "Manufacturing" },
	{ code: "332000", description: "Fabricated metal product mfg.", category: "Manufacturing" },
	{ code: "337000", description: "Furniture & related product mfg.", category: "Manufacturing" },
	{ code: "333000", description: "Machinery mfg.", category: "Manufacturing" },
	{ code: "339110", description: "Medical equipment & supplies mfg.", category: "Manufacturing" },
	{ code: "322000", description: "Paper mfg.", category: "Manufacturing" },
	{ code: "324100", description: "Petroleum & coal products mfg.", category: "Manufacturing" },
	{ code: "326000", description: "Plastics & rubber products mfg.", category: "Manufacturing" },
	{ code: "331000", description: "Primary metal mfg.", category: "Manufacturing" },
	{ code: "323100", description: "Printing & related support activities", category: "Manufacturing" },
	{ code: "313000", description: "Textile mills", category: "Manufacturing" },
	{ code: "314000", description: "Textile product mills", category: "Manufacturing" },
	{ code: "336000", description: "Transportation equipment mfg.", category: "Manufacturing" },
	{ code: "321000", description: "Wood product mfg.", category: "Manufacturing" },
	{ code: "339900", description: "Other miscellaneous mfg.", category: "Manufacturing" },
	{ code: "325100", description: "Basic chemical mfg.", category: "Manufacturing" },
	{ code: "325500", description: "Paint, coating, & adhesive mfg.", category: "Manufacturing" },
	{ code: "325300", description: "Pesticide, fertilizer, & other agricultural chemical mfg.", category: "Manufacturing" },
	{ code: "325410", description: "Pharmaceutical & medicine mfg.", category: "Manufacturing" },
	{ code: "325200", description: "Resin, synthetic rubber, & artificial & synthetic fibers & filaments mfg.", category: "Manufacturing" },
	{ code: "325600", description: "Soap, cleaning compound, & toilet preparation mfg.", category: "Manufacturing" },
	{ code: "325900", description: "Other chemical product & preparation mfg.", category: "Manufacturing" },
	{ code: "311110", description: "Animal food mfg.", category: "Manufacturing" },
	{ code: "311800", description: "Bakeries & tortilla & dry pasta mfg.", category: "Manufacturing" },
	{ code: "311500", description: "Dairy product mfg.", category: "Manufacturing" },
	{ code: "311400", description: "Fruit & vegetable preserving & speciality food mfg.", category: "Manufacturing" },
	{ code: "311200", description: "Grain & oilseed milling", category: "Manufacturing" },
	{ code: "311610", description: "Animal slaughtering & processing", category: "Manufacturing" },
	{ code: "311710", description: "Seafood product preparation & packaging", category: "Manufacturing" },
	{ code: "311300", description: "Sugar & confectionery product mfg.", category: "Manufacturing" },
	{ code: "311900", description: "Other food mfg. (including coffee, tea, flavorings, & seasonings)", category: "Manufacturing" },
	{ code: "316210", description: "Footwear mfg. (including leather, rubber, & plastics)", category: "Manufacturing" },
	{ code: "316110", description: "Leather & hide tanning & finishing", category: "Manufacturing" },
	{ code: "316990", description: "Other leather & allied product mfg.", category: "Manufacturing" },
	{ code: "327300", description: "Cement & concrete product mfg.", category: "Manufacturing" },
	{ code: "327100", description: "Clay product & refractory mfg.", category: "Manufacturing" },
	{ code: "327210", description: "Glass & glass product mfg.", category: "Manufacturing" },
	{ code: "327400", description: "Lime & gypsum product mfg.", category: "Manufacturing" },
	{ code: "327900", description: "Other nonmetallic mineral product mfg.", category: "Manufacturing" },
	{ code: "212110", description: "Coal mining", category: "Mining" },
	{ code: "211120", description: "Crude petroleum extraction", category: "Mining" },
	{ code: "212200", description: "Metal ore mining", category: "Mining" },
	{ code: "211130", description: "Natural gas extraction", category: "Mining" },
	{ code: "212300", description: "Nonmetallic mineral mining & quarrying", category: "Mining" },
	{ code: "213110", description: "Support activities for mining", category: "Mining" },
	{ code: "812111", description: "Barber shops", category: "Other Services & Repair" },
	{ code: "812112", description: "Beauty salons", category: "Other Services & Repair", keywords: "hair stylist hairdresser cosmetologist salon esthetician" },
	{ code: "812220", description: "Cemeteries & crematories", category: "Other Services & Repair" },
	{ code: "812310", description: "Coin-operated laundries & drycleaners", category: "Other Services & Repair" },
	{ code: "812320", description: "Drycleaning & laundry services (except coin-operated) (including laundry & drycleaning drop-off & pickup sites)", category: "Other Services & Repair" },
	{ code: "812210", description: "Funeral homes & funeral services", category: "Other Services & Repair" },
	{ code: "812330", description: "Linen & uniform supply", category: "Other Services & Repair" },
	{ code: "812113", description: "Nail salons", category: "Other Services & Repair", keywords: "nail technician manicure pedicure" },
	{ code: "812930", description: "Parking lots & garages", category: "Other Services & Repair" },
	{ code: "812910", description: "Pet care (except veterinary) services", category: "Other Services & Repair", keywords: "dog walker pet sitting pet grooming rover boarding" },
	{ code: "812920", description: "Photofinishing", category: "Other Services & Repair" },
	{ code: "812190", description: "Other personal care services (including diet & weight reducing centers)", category: "Other Services & Repair", keywords: "massage therapist spa wellness aesthetician" },
	{ code: "812990", description: "All other personal services", category: "Other Services & Repair", keywords: "wedding planner event planner personal concierge life coach" },
	{ code: "811120", description: "Automotive body, paint, interior, & glass repair", category: "Other Services & Repair" },
	{ code: "811110", description: "Automotive mechanical & electrical repair & maintenance", category: "Other Services & Repair" },
	{ code: "811190", description: "Other automotive repair & maintenance (including oil change & lubrication shops & car washes)", category: "Other Services & Repair" },
	{ code: "811310", description: "Commercial & industrial machinery & equipment (except automotive & electronic) repair & maintenance", category: "Other Services & Repair" },
	{ code: "811210", description: "Electronic & precision equipment repair & maintenance", category: "Other Services & Repair" },
	{ code: "811430", description: "Footwear & leather goods repair", category: "Other Services & Repair" },
	{ code: "811410", description: "Home & garden equipment & appliance repair & maintenance", category: "Other Services & Repair" },
	{ code: "811420", description: "Reupholstery & furniture repair", category: "Other Services & Repair" },
	{ code: "811490", description: "Other personal & household goods repair & maintenance", category: "Other Services & Repair" },
	{ code: "541100", description: "Legal services", category: "Professional, Scientific, & Technical Services", keywords: "lawyer attorney legal paralegal" },
	{ code: "541211", description: "Offices of certified public accountants", category: "Professional, Scientific, & Technical Services", keywords: "cpa accountant accounting" },
	{ code: "541214", description: "Payroll services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541213", description: "Tax preparation services", category: "Professional, Scientific, & Technical Services", keywords: "tax preparer enrolled agent" },
	{ code: "541219", description: "Other accounting services", category: "Professional, Scientific, & Technical Services", keywords: "bookkeeper bookkeeping accounting" },
	{ code: "541310", description: "Architectural services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541350", description: "Building inspection services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541340", description: "Drafting services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541330", description: "Engineering services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541360", description: "Geophysical surveying & mapping services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541320", description: "Landscape architecture services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541370", description: "Surveying & mapping (except geophysical) services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541380", description: "Testing laboratories & services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541510", description: "Computer systems design & related services", category: "Professional, Scientific, & Technical Services", keywords: "software developer programmer coding web development app engineer freelance tech saas it consultant cloud devops cybersecurity" },
	{ code: "541400", description: "Specialized design services (including interior, industrial, graphic, & fashion design)", category: "Professional, Scientific, & Technical Services", keywords: "graphic design ux ui web design interior design branding logo illustrator" },
	{ code: "541800", description: "Advertising, public relations, & related services", category: "Professional, Scientific, & Technical Services", keywords: "marketing advertising social media seo pr digital marketing" },
	{ code: "541600", description: "Management, scientific, & technical consulting services", category: "Professional, Scientific, & Technical Services", keywords: "consultant consulting management strategy business advisor coaching" },
	{ code: "541910", description: "Market research & public opinion polling", category: "Professional, Scientific, & Technical Services" },
	{ code: "541920", description: "Photographic services", category: "Professional, Scientific, & Technical Services", keywords: "photographer photography wedding portraits videography photo" },
	{ code: "541700", description: "Scientific research & development services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541930", description: "Translation & interpretation services", category: "Professional, Scientific, & Technical Services", keywords: "translator translation interpreter localization" },
	{ code: "541940", description: "Veterinary services", category: "Professional, Scientific, & Technical Services" },
	{ code: "541990", description: "All other professional, scientific, & technical services", category: "Professional, Scientific, & Technical Services", keywords: "freelancer professional services miscellaneous consulting" },
	{ code: "531100", description: "Lessors of real estate (including miniwarehouses & self-storage units)", category: "Real Estate & Rental & Leasing" },
	{ code: "531210", description: "Offices of real estate agents & brokers", category: "Real Estate & Rental & Leasing", keywords: "realtor real estate agent broker" },
	{ code: "531320", description: "Offices of real estate appraisers", category: "Real Estate & Rental & Leasing" },
	{ code: "531310", description: "Real estate property managers", category: "Real Estate & Rental & Leasing", keywords: "property manager rental management" },
	{ code: "531390", description: "Other activities related to real estate", category: "Real Estate & Rental & Leasing" },
	{ code: "532100", description: "Automotive equipment rental & leasing", category: "Real Estate & Rental & Leasing" },
	{ code: "532400", description: "Commercial & industrial machinery & equipment rental & leasing", category: "Real Estate & Rental & Leasing" },
	{ code: "532210", description: "Consumer electronics & appliances rental", category: "Real Estate & Rental & Leasing" },
	{ code: "532281", description: "Formal wear & costume rental", category: "Real Estate & Rental & Leasing" },
	{ code: "532310", description: "General rental centers", category: "Real Estate & Rental & Leasing" },
	{ code: "532283", description: "Home health equipment rental", category: "Real Estate & Rental & Leasing" },
	{ code: "532284", description: "Recreational goods rental", category: "Real Estate & Rental & Leasing" },
	{ code: "532282", description: "Video tape & disc rental", category: "Real Estate & Rental & Leasing" },
	{ code: "532289", description: "Other consumer goods rental", category: "Real Estate & Rental & Leasing" },
	{ code: "813000", description: "Religious, grantmaking, civic, professional, & similar organizations", category: "Other Services & Repair" },
	{ code: "444140", description: "Hardware retailers", category: "Retail Trade" },
	{ code: "444110", description: "Home centers", category: "Retail Trade" },
	{ code: "444200", description: "Lawn & garden equipment & supplies retailers", category: "Retail Trade" },
	{ code: "444120", description: "Paint & wallpaper retailers", category: "Retail Trade" },
	{ code: "444180", description: "Other building materials dealers", category: "Retail Trade" },
	{ code: "458110", description: "Clothing & clothing accessories retailers", category: "Retail Trade", keywords: "clothing boutique fashion apparel online seller" },
	{ code: "458310", description: "Jewelry retailers", category: "Retail Trade" },
	{ code: "458320", description: "Luggage & leather goods retailers", category: "Retail Trade" },
	{ code: "458210", description: "Shoe retailers", category: "Retail Trade" },
	{ code: "449210", description: "Electronics & appliance retailers (including computers)", category: "Retail Trade" },
	{ code: "445320", description: "Beer, wine, & liquor retailers", category: "Retail Trade" },
	{ code: "445250", description: "Fish & seafood retailers", category: "Retail Trade" },
	{ code: "445230", description: "Fruit & vegetable retailers", category: "Retail Trade" },
	{ code: "445100", description: "Grocery & convenience retailers", category: "Retail Trade" },
	{ code: "445240", description: "Meat retailers", category: "Retail Trade" },
	{ code: "445290", description: "Other specialty food retailers", category: "Retail Trade" },
	{ code: "445132", description: "Vending machine operators", category: "Retail Trade" },
	{ code: "449110", description: "Furniture retailers", category: "Retail Trade" },
	{ code: "449120", description: "Home furnishings retailers", category: "Retail Trade" },
	{ code: "457100", description: "Gasoline stations (including convenience stores with gas)", category: "Retail Trade" },
	{ code: "457210", description: "Fuel dealers (including heating oil & liquefied petroleum)", category: "Retail Trade" },
	{ code: "455000", description: "General merchandise retailers", category: "Retail Trade" },
	{ code: "456120", description: "Cosmetics, beauty supplies, & perfume retailers", category: "Retail Trade" },
	{ code: "456130", description: "Optical goods retailers", category: "Retail Trade" },
	{ code: "456110", description: "Pharmacies & drug retailers", category: "Retail Trade" },
	{ code: "456190", description: "Other health & personal care retailers", category: "Retail Trade" },
	{ code: "441300", description: "Automotive parts, accessories, & tire retailers", category: "Retail Trade" },
	{ code: "441222", description: "Boat dealers", category: "Retail Trade" },
	{ code: "441227", description: "Motorcycle, ATV , & all other motor vehicle dealers", category: "Retail Trade" },
	{ code: "441110", description: "New car dealers", category: "Retail Trade" },
	{ code: "441210", description: "Recreational vehicle dealers (including motor home & travel trailer dealers)", category: "Retail Trade" },
	{ code: "441120", description: "Used car dealers", category: "Retail Trade" },
	{ code: "459210", description: "Book retailers & news dealers (including newsstands)", category: "Retail Trade" },
	{ code: "459120", description: "Hobby, toy, & game retailers", category: "Retail Trade" },
	{ code: "459140", description: "Musical instrument, & supplies retailers", category: "Retail Trade" },
	{ code: "459130", description: "Sewing, needlework, & piece goods retailers", category: "Retail Trade" },
	{ code: "459110", description: "Sporting goods retailers", category: "Retail Trade" },
	{ code: "459920", description: "Art dealers", category: "Retail Trade" },
	{ code: "459310", description: "Florists", category: "Retail Trade" },
	{ code: "459420", description: "Gift, novelty, & souvenir retailers", category: "Retail Trade" },
	{ code: "459930", description: "Manufactured (mobile) home dealers", category: "Retail Trade" },
	{ code: "459410", description: "Office supplies & stationery retailers", category: "Retail Trade" },
	{ code: "459910", description: "Pet & pet supplies retailers", category: "Retail Trade" },
	{ code: "459510", description: "Used merchandise retailers", category: "Retail Trade", keywords: "reseller thrift vintage poshmark ebay consignment" },
	{ code: "459990", description: "All other miscellaneous retailers (including tobacco, candle, & trophy retailers) merchandise using such of products sold.", category: "Retail Trade", keywords: "etsy ebay amazon shopify online seller ecommerce crafts handmade resale" },
	{ code: "481000", description: "Air transportation", category: "Transportation & Warehousing" },
	{ code: "485510", description: "Charter bus industry", category: "Transportation & Warehousing" },
	{ code: "484110", description: "General freight trucking, local", category: "Transportation & Warehousing" },
	{ code: "484120", description: "General freight trucking, long distance", category: "Transportation & Warehousing" },
	{ code: "485210", description: "Interurban & rural bus transportation", category: "Transportation & Warehousing" },
	{ code: "486000", description: "Pipeline transportation", category: "Transportation & Warehousing" },
	{ code: "482110", description: "Rail transportation", category: "Transportation & Warehousing" },
	{ code: "487000", description: "Scenic & sightseeing transportation", category: "Transportation & Warehousing" },
	{ code: "485410", description: "School & employee bus transportation", category: "Transportation & Warehousing" },
	{ code: "484200", description: "Specialized freight trucking (including household moving vans)", category: "Transportation & Warehousing" },
	{ code: "485300", description: "Taxi, limousine, & ridesharing service", category: "Transportation & Warehousing", keywords: "uber lyft rideshare taxi driver chauffeur" },
	{ code: "485110", description: "Urban transit systems", category: "Transportation & Warehousing" },
	{ code: "483000", description: "Water transportation", category: "Transportation & Warehousing" },
	{ code: "485990", description: "Other transit & ground passenger transportation", category: "Transportation & Warehousing" },
	{ code: "488000", description: "Support activities for transportation (including motor vehicle towing)", category: "Transportation & Warehousing" },
	{ code: "492000", description: "Couriers & messengers", category: "Transportation & Warehousing", keywords: "doordash instacart uber eats grubhub postmates amazon flex delivery courier" },
	{ code: "493100", description: "Warehousing & storage (except leases of miniwarehouses & self-storage units)", category: "Transportation & Warehousing" },
	{ code: "221000", description: "Utilities", category: "Utilities" },
	{ code: "423200", description: "Furniture & home furnishing", category: "Wholesale Trade" },
	{ code: "423700", description: "Hardware & plumbing & heating equipment & supplies", category: "Wholesale Trade" },
	{ code: "423600", description: "Household appliances & electrical & electronic goods", category: "Wholesale Trade" },
	{ code: "423940", description: "Jewelry, watches, precious stones, & precious metals", category: "Wholesale Trade" },
	{ code: "423300", description: "Lumber & other construction materials", category: "Wholesale Trade" },
	{ code: "423800", description: "Machinery, equipment, & supplies", category: "Wholesale Trade" },
	{ code: "423500", description: "Metal & mineral (except petroleum)", category: "Wholesale Trade" },
	{ code: "423100", description: "Motor vehicle & motor vehicle parts & supplies", category: "Wholesale Trade" },
	{ code: "423400", description: "Professional & commercial equipment & supplies", category: "Wholesale Trade" },
	{ code: "423930", description: "Recyclable materials", category: "Wholesale Trade" },
	{ code: "423910", description: "Sporting & recreational goods & supplies", category: "Wholesale Trade" },
	{ code: "423920", description: "Toy & hobby goods & supplies", category: "Wholesale Trade" },
	{ code: "423990", description: "Other miscellaneous durable goods", category: "Wholesale Trade" },
	{ code: "424300", description: "Apparel, piece goods, & notions", category: "Wholesale Trade" },
	{ code: "424800", description: "Beer, wine, & distilled alcoholic beverages", category: "Wholesale Trade" },
	{ code: "424920", description: "Books, periodicals, & newspapers", category: "Wholesale Trade" },
	{ code: "424600", description: "Chemical & allied products", category: "Wholesale Trade" },
	{ code: "424210", description: "Drugs & druggists' sundries", category: "Wholesale Trade" },
	{ code: "424500", description: "Farm product raw materials", category: "Wholesale Trade" },
	{ code: "424910", description: "Farm supplies", category: "Wholesale Trade" },
	{ code: "424930", description: "Flower, nursery stock, & florists' supplies", category: "Wholesale Trade" },
	{ code: "424400", description: "Grocery & related products", category: "Wholesale Trade" },
	{ code: "424950", description: "Paint, varnish, & supplies", category: "Wholesale Trade" },
	{ code: "424100", description: "Paper & paper products", category: "Wholesale Trade" },
	{ code: "424700", description: "Petroleum & petroleum products", category: "Wholesale Trade" },
	{ code: "424940", description: "Tobacco products & electronic cigarettes", category: "Wholesale Trade" },
	{ code: "424990", description: "Other miscellaneous nondurable goods", category: "Wholesale Trade" },
	{ code: "425120", description: "Wholesale trade agents & brokers", category: "Wholesale Trade" },
	{ code: "999000", description: "Unclassified establishments (unable to classify)", category: "Other / Unclassified", keywords: "other unknown unclassified miscellaneous" },
];

export const BUSINESS_CODE_CATEGORIES: string[] = Array.from(
	new Set(BUSINESS_CODES.map((entry) => entry.category))
).sort((a, b) => {
	if (a === 'Other / Unclassified') return 1;
	if (b === 'Other / Unclassified') return -1;
	return a.localeCompare(b);
});

const CODE_BY_ID = new Map<string, BusinessCodeEntry>(
	BUSINESS_CODES.map((entry) => [entry.code, entry])
);

export function lookupBusinessCode(code: string | null | undefined): BusinessCodeEntry | null {
	if (!code) return null;
	return CODE_BY_ID.get(code.trim()) ?? null;
}

const STOP_WORDS = new Set([
	'and', 'the', 'for', 'with', 'from', 'into', 'self', 'employed', 'business',
	'service', 'services', 'private', 'independent', 'freelance', 'my', 'of', 'in', 'a', 'an'
]);

function scoreEntry(entry: BusinessCodeEntry, tokens: string[], rawQuery: string): number {
	const codeLower = entry.code.toLowerCase();
	const descLower = entry.description.toLowerCase();
	const catLower = entry.category.toLowerCase();
	const kwLower = (entry.keywords ?? '').toLowerCase();
	let score = 0;

	if (codeLower === rawQuery) score += 200;
	else if (codeLower.startsWith(rawQuery)) score += 120;

	if (kwLower.includes(rawQuery)) score += 80;
	if (descLower.includes(rawQuery)) score += 70;
	if (catLower.includes(rawQuery)) score += 30;

	let matchedTokens = 0;
	for (const tok of tokens) {
		let hit = false;
		if (codeLower.includes(tok)) { score += 50; hit = true; }
		if (kwLower.includes(tok)) { score += 40; hit = true; }
		if (descLower.includes(tok)) { score += 30; hit = true; }
		if (catLower.includes(tok)) { score += 12; hit = true; }
		if (hit) matchedTokens++;
	}
	if (tokens.length > 0 && matchedTokens === tokens.length) {
		score += 45;
	}
	return score;
}

export function searchBusinessCodes(
	query: string,
	category = ''
): BusinessCodeEntry[] {
	const trimmed = query.trim().toLowerCase();
	const pool = category
		? BUSINESS_CODES.filter((entry) => entry.category === category)
		: BUSINESS_CODES;
	if (!trimmed) return pool;

	const tokens = trimmed
		.split(/[\s,/&-]+/)
		.map((t) => t.trim())
		.filter((t) => t.length >= 2);

	const scored: Array<{ entry: BusinessCodeEntry; score: number }> = [];
	for (const entry of pool) {
		const score = scoreEntry(entry, tokens, trimmed);
		if (score > 0) {
			scored.push({ entry, score });
		}
	}
	scored.sort((a, b) => b.score - a.score || a.entry.code.localeCompare(b.entry.code));
	return scored.map((item) => item.entry);
}

export function suggestBusinessCodesFromActivity(
	activityText: string | null | undefined,
	limit = 5
): BusinessCodeEntry[] {
	const trimmed = (activityText ?? '').trim().toLowerCase();
	if (!trimmed) return [];

	const rawTokens = trimmed
		.split(/[\s,/&-]+/)
		.map((t) => t.trim())
		.filter((t) => t.length >= 3 && !STOP_WORDS.has(t));
	const tokens = rawTokens.length > 0 ? rawTokens : trimmed.split(/\s+/).filter((t) => t.length >= 2);
	if (tokens.length === 0) return [];

	const scored: Array<{ entry: BusinessCodeEntry; score: number }> = [];
	for (const entry of BUSINESS_CODES) {
		if (entry.code === '999000') continue;
		const score = scoreEntry(entry, tokens, trimmed);
		if (score > 0) {
			scored.push({ entry, score });
		}
	}
	scored.sort((a, b) => b.score - a.score || a.entry.code.localeCompare(b.entry.code));
	return scored.slice(0, limit).map((item) => item.entry);
}
