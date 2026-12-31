# Move to Browserust

Open **Settings → Import data**. No Browserust account is needed. Keep your old browser and its data until you have checked what transferred.

## Move open tabs before closing the old browser

For a few tabs, expand **Paste tab links** and paste one web address per line. A text file can also contain one URL per line or OneTab-style `URL | title` entries. You can also save tabs as bookmarks and select an exported HTML file under **Open tabs**. This option takes all the links in that file.

To move a whole set of windows from a compatible Chromium browser or Firefox, use our optional local helper.

1. Download [Browserust Tab Export](https://github.com/veki34715-create/browserust/releases/download/v2.4.0/Browserust-Tab-Export.zip) and extract the ZIP. You can inspect the [four source files](../tools/tab-export) first.
2. In Chrome, Brave or Edge, open `chrome://extensions`, `brave://extensions` or `edge://extensions`. Enable Developer mode and choose **Load unpacked**. Select the extracted folder containing `manifest.json`. See [Chrome's instructions](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world). In Firefox, open `about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on**, and select `manifest.json`. If your browser restricts extensions, use the file or paste options above.
3. Click **Browserust Tab Export** in the extensions menu and choose **Save tab list**. Keep the file private. Even an ordinary URL can contain sensitive information. Remove the helper afterward and return Developer mode to its previous setting.
4. In Browserust select **Open tabs** and choose `Browserust-tabs.json`. Review the count, then import. Repeat per profile if needed.

The helper uses the [tabs permission](https://developer.chrome.com/docs/extensions/reference/api/tabs) only when you open it. It saves regular HTTP and HTTPS titles and addresses locally. It excludes private, internal and local file pages. There is no background service or network upload. Browserust accepts up to 500 tabs per import, skips duplicate links and opens them in the background. Window layout, page state and unsaved forms do not transfer.

## Bring bookmarks, history and preferences

Close the other browser so its files are up to date. Choose **Find browser profiles**, then **Review** next to your profile. If necessary use **Choose a profile folder** with the individual profile directory. Check the categories and settings listed in the preview. Only select settings if you want to replace the corresponding Browserust choices.

| Source | Available data |
| --- | --- |
| Chrome, Edge, Brave and compatible Chromium profiles | Bookmarks, recent history and recognized preferences such as home, startup pages, bookmarks bar, suggestions and search provider |
| Firefox and compatible profiles | Bookmarks and history from Places, supported home, startup, search and toolbar preferences from the profile |
| Safari and other browsers with bookmark export | Export bookmarks as HTML and select **Bookmarks or settings** |
| Browserust | Choose a copy of `profile.json` for compatible bookmarks, history, saved tabs and preferences |
| Other tab tools | Under **Open tabs** choose TXT, HTML, a JSON array of URLs or JSON with a `tabs` array of objects containing `url` and optional `title` |

Browser versions, operating systems and profile locations vary. Some settings may be absent, and a locked database may need another attempt. The preview lists detected categories. Browserust keeps existing bookmarks and recent history first. To keep more history, raise the history limit in **Advanced** before importing. Portable text exports must be UTF-8 and at most 24 MiB.

## Saved sign-ins

Use your old browser's password export on a trusted device. A CSV is **plain text**. Keep it out of shared folders and cloud storage. Go to **Import data → Open password vault**, create or unlock your local vault, then choose **Import CSV**. Use a file with URL, username and password columns. Browserust skips repeated site and username pairs. Verify the entries and delete the temporary export when finished.

Sign in to sites again as needed. The vault is for manual use. Active login cookies, tokens, passkeys, payment cards, extension data and unsupported browser-specific preferences stay in the source browser. Browserust does not open other browsers' password databases or copy authenticated sessions.
