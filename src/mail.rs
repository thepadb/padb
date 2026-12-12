use laravel::mail::{Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart, SinglePart, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub encryption: String,
}

// Stand-in for Laravel PHP's SMTP mailer until Laravel Rust has it. See ADR 0022.
pub struct SmtpTransport(AsyncSmtpTransport<Tokio1Executor>);

impl SmtpTransport {
    pub fn new(config: &SmtpConfig) -> laravel::Result<Self> {
        let builder = match config.encryption.as_str() {
            "tls" => {
                AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host).map_err(smtp_error)?
            }
            "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
                .map_err(smtp_error)?,
            "none" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host),
            _ => return Err(laravel::Error::msg("Invalid MAIL_ENCRYPTION")),
        };
        let mut builder = builder.port(config.port);
        match (&config.username, &config.password) {
            (Some(username), Some(password)) if config.encryption != "none" => {
                builder = builder.credentials(Credentials::new(username.clone(), password.clone()));
            }
            (None, None) => {}
            _ => {
                return Err(laravel::Error::msg(
                    "SMTP credentials require both settings and TLS",
                ));
            }
        }
        Ok(Self(builder.build()))
    }
}

fn smtp_error(_: impl std::error::Error) -> laravel::Error {
    laravel::Error::msg("SMTP could not deliver the message")
}

fn mailbox(address: &impl ToString) -> laravel::Result<Mailbox> {
    address.to_string().parse().map_err(smtp_error)
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let mut message = Message::builder()
            .from(mailbox(email.from())?)
            .subject(email.subject());
        for address in email.to() {
            message = message.to(mailbox(address)?);
        }
        for address in email.cc() {
            message = message.cc(mailbox(address)?);
        }
        for address in email.bcc() {
            message = message.bcc(mailbox(address)?);
        }
        for address in email.reply_to() {
            message = message.reply_to(mailbox(address)?);
        }
        let text = SinglePart::builder()
            .header(ContentType::TEXT_PLAIN)
            .body(email.text().unwrap_or_default().to_owned());
        let message = if let Some(html) = email.html() {
            message.multipart(
                MultiPart::alternative().singlepart(text).singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_HTML)
                        .body(html.to_owned()),
                ),
            )
        } else {
            message.singlepart(text)
        };
        let response = self
            .0
            .send(message.map_err(smtp_error)?)
            .await
            .map_err(smtp_error)?;
        Ok(SentMessage::new(
            response.message().next().unwrap_or_default().to_owned(),
        ))
    }
}
