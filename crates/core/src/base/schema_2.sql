-- Ce que l'app savait du site quand elle a rédigé l'email. S'il a changé depuis, l'email ne part pas.
ALTER TABLE email_drafts ADD COLUMN site_vu TEXT NOT NULL DEFAULT '';
