import { closeSync, openSync, ftruncateSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EDIT, c, del, fixture, get, patch, post, put } from "../lib.mjs";

const big = join(tmpdir(), "listings-parity-big.png");
const fd = openSync(big, "w");
ftruncateSync(fd, 15 * 1024 * 1024 + 1);
closeSync(fd);

const UPLOAD = "/upload/androidpublisher/v3/applications/com.acme.app/edits/edit-1";
const listing = (language) => `${EDIT}/listings/${language}`;
const images = (language, type) => `${EDIT}/listings/${language}/${type}`;
const uploads = (language, type) => `${UPLOAD}/listings/${language}/${type}`;
const notFound = { status: 404, body: "Listing for language 'en-US' not found." };
const full = {
  language: "en-US",
  title: "Acme",
  short_description: "Short",
  full_description: "Long",
};

export default [
  c("list_listings", {}, [
    get(`${EDIT}/listings`, { listings: [{ language: "en-US", title: "Acme" }] }),
  ]),
  c(
    "list_listings",
    {},
    [get(`${EDIT}/listings`, { status: 500, body: "boom" })],
    "failing read deletes the edit",
  ),
  c("list_listings", { package_name: "com.other.app" }, [], "package override"),
  c("get_listing", { language: "de-DE" }, [
    get(listing("de-DE"), { language: "de-DE", title: "Acme" }),
  ]),
  c(
    "get_listing",
    { language: "pt BR/x" },
    [get(listing("pt%20BR%2Fx"), { language: "x" })],
    "encoded language",
  ),
  c("get_listing", { language: "fr-FR" }, [get(listing("fr-FR"), notFound)], "missing locale"),
  c("get_app_details", {}, [
    get(`${EDIT}/details`, { defaultLanguage: "en-US", contactEmail: "hi@acme.com" }),
  ]),
  c("list_listing_images", { language: "en-US", image_type: "phoneScreenshots" }, [
    get(images("en-US", "phoneScreenshots"), {
      images: [{ id: "img-1", url: "https://x/y", sha1: "a", sha256: "b" }],
    }),
  ]),
  c(
    "list_listing_images",
    { language: "en-US", image_type: "tvBanner" },
    [get(images("en-US", "tvBanner"), {})],
    "tv banner",
  ),
  c("update_listing", { language: "en-US", title: "Acme" }, [
    patch(listing("en-US"), { language: "en-US", title: "Acme" }),
  ]),
  c(
    "update_listing",
    { ...full, video: "" },
    [patch(listing("en-US"), { language: "en-US" })],
    "all fields, empty video",
  ),
  c(
    "update_listing",
    { language: "en-US", video: "https://youtu.be/x" },
    [patch(listing("en-US"), {})],
    "video only",
  ),
  c(
    "update_listing",
    full,
    [
      patch(listing("en-US"), notFound),
      put(listing("en-US"), { language: "en-US", title: "Acme" }),
    ],
    "creates missing locale",
  ),
  c(
    "update_listing",
    { language: "en-US", title: "Acme" },
    [patch(listing("en-US"), notFound)],
    "partial update of missing locale",
  ),
  c(
    "update_listing",
    { language: "en-US", short_description: "S" },
    [patch(listing("en-US"), notFound)],
    "missing title and full",
  ),
  c(
    "update_listing",
    { language: "en-US" },
    [patch(listing("en-US"), notFound)],
    "nothing to change, missing locale",
  ),
  c(
    "update_listing",
    { language: "en-US", title: "A" },
    [patch(listing("en-US"), { status: 500, body: "boom" })],
    "non-404 error",
  ),
  c(
    "update_listing",
    full,
    [patch(listing("en-US"), notFound), put(listing("en-US"), { status: 400, body: "bad" })],
    "create fails",
  ),
  c(
    "update_listing",
    { language: "en-US", title: "A", validate_only: true },
    [patch(listing("en-US"), {})],
    "validate only",
  ),
  c(
    "update_listing",
    {
      language: "en-US",
      title: "A",
      changes_not_sent_for_review: true,
      changes_in_review_behavior: "ERROR_IF_IN_REVIEW",
    },
    [patch(listing("en-US"), {})],
    "commit options",
  ),
  c(
    "update_listing",
    { language: "en-US", title: "A" },
    [patch(listing("en-US"), {}), post(`${EDIT}:commit`, { status: 400, body: "rejected" })],
    "commit fails",
  ),
  c("update_listing", { language: "en-US", title: "x".repeat(31) }, [], "title too long"),
  c(
    "update_listing",
    { language: "en-US", short_description: "x".repeat(81) },
    [],
    "short too long",
  ),
  c(
    "update_listing",
    { language: "en-US", full_description: "x".repeat(4001) },
    [],
    "full too long",
  ),
  c(
    "update_app_details",
    {
      contact_email: "hi@acme.com",
      contact_phone: "+41791234567",
      contact_website: "https://acme.com",
      default_language: "en-US",
    },
    [patch(`${EDIT}/details`, { contactEmail: "hi@acme.com" })],
  ),
  c(
    "update_app_details",
    { contact_email: "hi@acme.com" },
    [patch(`${EDIT}/details`, {})],
    "one field",
  ),
  c("update_app_details", {}, [patch(`${EDIT}/details`, {})], "no fields"),
  c(
    "update_app_details",
    { default_language: "de-DE", validate_only: true },
    [patch(`${EDIT}/details`, {})],
    "validate only",
  ),
  c(
    "update_app_details",
    { default_language: "de-DE" },
    [patch(`${EDIT}/details`, { status: 400, body: "bad" })],
    "upstream error",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "icon", file_path: fixture("listings-icon.png") },
    [post(uploads("en-US", "icon"), { image: { id: "i1" } })],
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "phoneScreenshots",
      file_paths: [fixture("listings-shot1.png"), fixture("listings-shot2.jpg")],
    },
    [post(uploads("en-US", "phoneScreenshots"), [{ image: { id: "a" } }, { image: { id: "b" } }])],
    "several files",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "phoneScreenshots",
      file_paths: [fixture("listings-shot1.png")],
    },
    [post(uploads("en-US", "phoneScreenshots"), { image: { id: "a" } })],
    "one file in file_paths",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "phoneScreenshots",
      file_paths: [fixture("listings-shot1.png"), fixture("listings-shot2.jpg")],
      replace_existing: true,
    },
    [
      del(images("en-US", "phoneScreenshots"), ""),
      post(uploads("en-US", "phoneScreenshots"), { image: { id: "a" } }),
    ],
    "replace existing",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "icon",
      file_path: fixture("listings-icon.png"),
      replace_existing: true,
    },
    [del(images("en-US", "icon"), { status: 500, body: "boom" })],
    "replace existing fails",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "phoneScreenshots",
      file_paths: [fixture("listings-shot1.png"), fixture("listings-shot2.jpg")],
    },
    [post(uploads("en-US", "phoneScreenshots"), { status: 400, body: "bad image" })],
    "upload fails",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "phoneScreenshots",
      file_paths: [fixture("listings-shot1.png"), fixture("listings-shot2.jpg")],
      validate_only: true,
    },
    [post(uploads("en-US", "phoneScreenshots"), {})],
    "validate only",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "icon", file_path: fixture("listings-upper.PNG") },
    [post(uploads("en-US", "icon"), {})],
    "uppercase extension",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "icon",
      file_path: fixture("listings-icon.png"),
      file_paths: [fixture("listings-icon.png")],
    },
    [],
    "both sources",
  ),
  c("upload_listing_image", { language: "en-US", image_type: "icon" }, [], "no source"),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "icon",
      file_paths: [fixture("listings-icon.png"), fixture("listings-upper.PNG")],
    },
    [],
    "several files for a singular type",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "phoneScreenshots",
      file_paths: Array.from({ length: 9 }, (_, i) => `/tmp/${i}.png`),
    },
    [],
    "too many files",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "phoneScreenshots", file_paths: [] },
    [],
    "empty file_paths",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "icon", file_path: fixture("listings-icon.gif") },
    [],
    "unsupported extension",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "icon", file_path: "/tmp/NOEXT" },
    [],
    "no extension",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "icon", file_path: "/nonexistent/icon.png" },
    [],
    "missing file",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "icon", file_path: "/tmp/dir.png/" },
    [],
    "trailing slash",
  ),
  c(
    "upload_listing_image",
    { language: "en-US", image_type: "icon", file_path: big },
    [],
    "over the size limit",
  ),
  c(
    "upload_listing_image",
    {
      language: "en-US",
      image_type: "phoneScreenshots",
      file_paths: [fixture("listings-shot1.png"), fixture("listings-icon.gif")],
    },
    [],
    "second file unsupported",
  ),
  c("delete_listing", { language: "fr-FR" }, [del(listing("fr-FR"), "")]),
  c(
    "delete_listing",
    { language: "fr-FR", validate_only: true },
    [del(listing("fr-FR"), "")],
    "validate only",
  ),
  c("delete_listing", { language: "fr-FR" }, [del(listing("fr-FR"), notFound)], "upstream error"),
  c("delete_all_listings", {}, [del(`${EDIT}/listings`, "")]),
  c("delete_all_listings", { validate_only: true }, [del(`${EDIT}/listings`, "")], "validate only"),
  c(
    "delete_all_listings",
    { changes_in_review_behavior: "CANCEL_IN_REVIEW_AND_SUBMIT" },
    [del(`${EDIT}/listings`, "")],
    "commit options",
  ),
  c("delete_listing_image", { language: "en-US", image_type: "icon", image_id: "img-1" }, [
    del(images("en-US", "icon") + "/img-1", ""),
  ]),
  c(
    "delete_listing_image",
    { language: "en-US", image_type: "icon", image_id: "a b/c" },
    [del(images("en-US", "icon") + "/a%20b%2Fc", "")],
    "encoded id",
  ),
  c(
    "delete_listing_image",
    { language: "en-US", image_type: "icon", image_id: "img-1", validate_only: true },
    [del(images("en-US", "icon") + "/img-1", "")],
    "validate only",
  ),
  c("delete_all_listing_images", { language: "en-US", image_type: "phoneScreenshots" }, [
    del(images("en-US", "phoneScreenshots"), ""),
  ]),
  c(
    "delete_all_listing_images",
    { language: "en-US", image_type: "wearScreenshots", validate_only: true },
    [del(images("en-US", "wearScreenshots"), "")],
    "validate only",
  ),
  c(
    "delete_all_listing_images",
    { language: "en-US", image_type: "bogus" },
    [],
    "invalid image type",
  ),
];
