use laravel::mail::{Mailable, Message};

#[derive(Debug)]
pub struct OrderConfirmed {
    pub order_id: u64,
}

impl Mailable for OrderConfirmed {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(format!("Order #{} confirmed", self.order_id))
            .text(format!("Your order #{} has been confirmed.", self.order_id)))
    }
}
