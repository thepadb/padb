//! PROTOTYPE: SMTP transport, the first draft of an upstream PR (laravel-rust issue #500).
use laravel::mail::{Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart, SinglePart, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    /// `tls` (implicit, 465), `starttls` (587), or `none` (Mailpit).
    pub encryption: String,
}

pub struct SmtpTransport {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn new(config: &SmtpConfig) -> laravel::Result<Self> {
        let builder = match config.encryption.as_str() {
            "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host).map_err(|e| laravel::Error::msg(e.to_string()))?,
            "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host).map_err(|e| laravel::Error::msg(e.to_string()))?,
            _ => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host),
        };
        let mut builder = builder.port(config.port);
        if let (Some(user), Some(pass)) = (&config.username, &config.password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }
        Ok(Self { mailer: builder.build() })
    }
}

fn mailbox(address: &impl ToString) -> laravel::Result<Mailbox> {
    address.to_string().parse::<Mailbox>().map_err(|e| laravel::Error::msg(e.to_string()))
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let mut message = Message::builder().from(mailbox(email.from())?).subject(email.subject());
        for to in email.to() {
            message = message.to(mailbox(to)?);
        }
        for cc in email.cc() {
            message = message.cc(mailbox(cc)?);
        }
        for bcc in email.bcc() {
            message = message.bcc(mailbox(bcc)?);
        }
        for reply in email.reply_to() {
            message = message.reply_to(mailbox(reply)?);
        }
        let body = MultiPart::alternative()
            .singlepart(SinglePart::builder().header(ContentType::TEXT_PLAIN).body(email.text().unwrap_or_default().to_owned()))
            .singlepart(SinglePart::builder().header(ContentType::TEXT_HTML).body(email.html().unwrap_or_default().to_owned()));
        let message = message.multipart(body).map_err(|e| laravel::Error::msg(e.to_string()))?;
        let response = self.mailer.send(message).await.map_err(|e| laravel::Error::msg(e.to_string()))?;
        Ok(SentMessage::new(response.message().next().unwrap_or_default().to_owned()))
    }
}
